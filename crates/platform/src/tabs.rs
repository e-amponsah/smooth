//! The tabs of a browser, the way screen readers get at them.
use crate::util::hwnd;
use crate::wins;
use smooth_core::tasks::playing;
use std::time::Duration;
use windows::core::*;
use windows::Win32::System::Com::*;
use windows::Win32::UI::Accessibility::*;
use windows::Win32::UI::WindowsAndMessaging::IsIconic;

/// How long a browser may take for an answer, in milliseconds.
const PATIENCE: u32 = 1000;
/// More parts than any browser has around its pages.
const PARTS: usize = 3000;

/// The tabs of these windows, each with its window and its name. The pages themselves are left alone: they can be
/// huge, and what is in them is nobody's business.
fn list(windows: &[isize]) -> Result<Vec<(isize, String, IUIAutomationElement)>> {
    let mut out = vec![];
    unsafe {
        let ui: IUIAutomation2 = CoCreateInstance(&CUIAutomation8, None, CLSCTX_INPROC_SERVER)?;
        ui.SetConnectionTimeout(PATIENCE)?;
        ui.SetTransactionTimeout(PATIENCE)?;
        let (all, wanted) = (ui.ControlViewCondition()?, ui.CreateCacheRequest()?);
        wanted.AddProperty(UIA_ControlTypePropertyId)?;
        wanted.AddProperty(UIA_NamePropertyId)?;
        for h in windows {
            let Ok(root) = ui.ElementFromHandle(hwnd(*h)) else { continue };
            let (mut parts, mut at) = (vec![root], 0);
            while at < parts.len() && parts.len() < PARTS {
                let inside = parts[at].FindAllBuildCache(TreeScope_Children, &all, &wanted);
                at += 1;
                let Ok(inside) = inside else { continue };
                for i in 0..inside.Length()? {
                    let e = inside.GetElement(i)?;
                    match e.CachedControlType()? {
                        t if t == UIA_TabItemControlTypeId => out.push((*h, e.CachedName().unwrap_or_default().to_string(), e)),
                        t if t == UIA_DocumentControlTypeId => {}
                        _ => parts.push(e),
                    }
                }
            }
        }
    }
    Ok(out)
}

/// Turn to the tab that plays `title`, and say which window it is in.
fn turn(tabs: &[(isize, String, IUIAutomationElement)], title: &str) -> Option<isize> {
    let names: Vec<String> = tabs.iter().map(|t| t.1.clone()).collect();
    let (window, _, tab) = &tabs[playing(title, &names)?];
    unsafe { tab.GetCurrentPatternAs::<IUIAutomationSelectionItemPattern>(UIA_SelectionItemPatternId).and_then(|p| p.Select()).ok()? };
    Some(*window)
}

/// Bring the tab that plays `title` forward, or `otherwise` if none of these windows has it.
pub fn show(windows: &[isize], title: &str, otherwise: isize) {
    if let Some(w) = list(windows).ok().and_then(|t| turn(&t, title)) {
        return wins::activate(w);
    }
    let minimized = unsafe { IsIconic(hwnd(otherwise)).as_bool() };
    wins::activate(otherwise);
    if minimized {
        // Edge has no tabs until its window is back.
        for _ in 0..20 {
            std::thread::sleep(Duration::from_millis(50));
            match list(&[otherwise]) {
                Ok(tabs) if tabs.is_empty() => {}
                Ok(tabs) => {
                    turn(&tabs, title);
                    return;
                }
                Err(_) => return,
            }
        }
    }
}
