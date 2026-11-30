//! Limits the webview's menu in text boxes to editing (ADR-0022). Without this it also
//! offers things such as importing passwords into the browser engine.

/// The webview's language-independent item names. Anything not listed is removed, so an
/// item added by a later webview version stays out.
const EDITING_ITEMS: [&str; 8] = [
    "emoji",
    "undo",
    "redo",
    "cut",
    "copy",
    "paste",
    "pasteAndMatchStyle",
    "selectAll",
];

#[cfg(windows)]
pub fn limit_to_editing(window: &tauri::WebviewWindow) -> tauri::Result<()> {
    window.with_webview(|webview| {
        if let Err(error) = native::filter_menus(&webview.controller()) {
            eprintln!("could not limit the text box menu: {error}");
        }
    })
}

#[cfg(windows)]
mod native {
    use super::{MenuItem, positions_to_remove};
    use webview2_com::Microsoft::Web::WebView2::Win32::{
        COREWEBVIEW2_CONTEXT_MENU_ITEM_KIND, COREWEBVIEW2_CONTEXT_MENU_ITEM_KIND_SEPARATOR,
        ICoreWebView2_11, ICoreWebView2ContextMenuItem, ICoreWebView2ContextMenuItemCollection,
        ICoreWebView2ContextMenuRequestedEventArgs, ICoreWebView2Controller,
    };
    use webview2_com::{ContextMenuRequestedEventHandler, take_pwstr};
    use windows_core::{Interface, PWSTR};

    pub fn filter_menus(controller: &ICoreWebView2Controller) -> windows_core::Result<()> {
        let handler = ContextMenuRequestedEventHandler::create(Box::new(|_, arguments| {
            let Some(arguments) = arguments else {
                return Ok(());
            };
            // A menu that cannot be filtered is not shown.
            remove_other_items(&arguments).or_else(|_| {
                // SAFETY: the arguments are valid for the duration of this event.
                unsafe { arguments.SetHandled(true) }
            })
        }));
        let mut token = 0;
        // SAFETY: the controller belongs to a live webview, and Tauri runs this on the
        // thread that owns it. The webview keeps the handler for as long as it lives.
        unsafe {
            controller
                .CoreWebView2()?
                .cast::<ICoreWebView2_11>()?
                .add_ContextMenuRequested(&handler, &raw mut token)
        }
    }

    fn remove_other_items(
        arguments: &ICoreWebView2ContextMenuRequestedEventArgs,
    ) -> windows_core::Result<()> {
        // SAFETY: the arguments are valid for the duration of this event.
        let menu = unsafe { arguments.MenuItems() }?;
        let names = item_names(&menu)?;
        let items: Vec<MenuItem> = names
            .iter()
            .map(|name| {
                name.as_deref()
                    .map_or(MenuItem::Separator, MenuItem::Command)
            })
            .collect();
        for position in positions_to_remove(&items) {
            let position = u32::try_from(position).expect("a menu is short");
            // SAFETY: positions come from this collection and are removed last first.
            unsafe { menu.RemoveValueAtIndex(position) }?;
        }
        Ok(())
    }

    /// One entry per item, in order; `None` for a separator.
    fn item_names(
        menu: &ICoreWebView2ContextMenuItemCollection,
    ) -> windows_core::Result<Vec<Option<String>>> {
        let mut count = 0;
        // SAFETY: `count` outlives the call.
        unsafe { menu.Count(&raw mut count) }?;
        (0..count)
            // SAFETY: the position is below the collection's count.
            .map(|position| item_name(&unsafe { menu.GetValueAtIndex(position) }?))
            .collect()
    }

    fn item_name(item: &ICoreWebView2ContextMenuItem) -> windows_core::Result<Option<String>> {
        let mut kind = COREWEBVIEW2_CONTEXT_MENU_ITEM_KIND::default();
        // SAFETY: `kind` outlives the call.
        unsafe { item.Kind(&raw mut kind) }?;
        if kind == COREWEBVIEW2_CONTEXT_MENU_ITEM_KIND_SEPARATOR {
            return Ok(None);
        }
        let mut name = PWSTR::null();
        // SAFETY: the webview allocates the text, and `take_pwstr` frees it.
        unsafe { item.Name(&raw mut name) }?;
        Ok(Some(take_pwstr(name)))
    }
}

#[derive(Debug, Clone, Copy)]
enum MenuItem<'a> {
    Separator,
    Command(&'a str),
}

/// Positions to remove, last first so that removing one does not move the others.
/// Separators stay only between two items that are kept.
fn positions_to_remove(items: &[MenuItem]) -> Vec<usize> {
    let mut removed = Vec::new();
    let mut pending_separator = None;
    let mut kept_any = false;
    for (position, item) in items.iter().enumerate() {
        match item {
            MenuItem::Separator if kept_any && pending_separator.is_none() => {
                pending_separator = Some(position);
            }
            MenuItem::Command(name) if EDITING_ITEMS.contains(name) => {
                kept_any = true;
                pending_separator = None;
            }
            _ => removed.push(position),
        }
    }
    removed.extend(pending_separator);
    removed.sort_unstable_by(|a, b| b.cmp(a));
    removed
}

#[cfg(test)]
mod tests {
    use super::*;
    use MenuItem::{Command, Separator};

    fn remaining<'a>(mut items: Vec<MenuItem<'a>>) -> Vec<&'a str> {
        for position in positions_to_remove(&items) {
            items.remove(position);
        }
        items
            .iter()
            .map(|item| match item {
                Separator => "-",
                Command(name) => name,
            })
            .collect()
    }

    #[test]
    fn importing_passwords_is_removed_and_editing_stays() {
        let menu = vec![
            Command("emoji"),
            Separator,
            Command("importPasswords"),
            Separator,
            Command("undo"),
            Separator,
            Command("cut"),
            Command("copy"),
            Command("paste"),
            Command("pasteAndMatchStyle"),
            Command("selectAll"),
        ];

        assert_eq!(
            remaining(menu),
            [
                "emoji",
                "-",
                "undo",
                "-",
                "cut",
                "copy",
                "paste",
                "pasteAndMatchStyle",
                "selectAll"
            ]
        );
    }

    #[test]
    fn unknown_items_leave_no_stray_separators() {
        let menu = vec![
            Command("somethingNew"),
            Separator,
            Command("paste"),
            Separator,
            Command("inspectElement"),
        ];

        assert_eq!(remaining(menu), ["paste"]);
    }

    #[test]
    fn a_menu_without_editing_items_ends_up_empty() {
        let menu = vec![Separator, Command("print"), Separator];

        assert!(remaining(menu).is_empty());
    }
}
