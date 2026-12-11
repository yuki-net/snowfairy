use super::*;

use super::command_data::BUILTIN_COMMANDS;

/// コアコマンドの静的宣言。`shortcuts` は既定 Keymap の正本になる。
#[derive(Clone, Copy, Debug)]
pub struct BuiltinCommand {
    pub id: &'static str,
    pub label: &'static str,
    pub icon: &'static str,
    pub category: Option<&'static str>,
    pub order: i32,
    pub shortcuts: &'static [&'static str],
    pub palette: bool,
    pub invoke: bool,
}

impl BuiltinCommand {
    pub fn declaration(self) -> CommandDeclaration {
        let mut declaration = CommandDeclaration::new(self.id, self.label, self.icon, self.order);
        declaration.shortcuts = self
            .shortcuts
            .iter()
            .map(|shortcut| shortcut.to_string())
            .collect();
        declaration.category = self.category.map(Into::into);
        declaration.palette = self.palette;
        declaration.invoke = self.invoke;
        declaration
    }
}

pub(super) const fn command(
    id: &'static str,
    label: &'static str,
    icon: &'static str,
    order: i32,
    shortcuts: &'static [&'static str],
) -> BuiltinCommand {
    BuiltinCommand {
        id,
        label,
        icon,
        category: None,
        order,
        shortcuts,
        palette: false,
        invoke: false,
    }
}

pub(super) const fn palette(mut command: BuiltinCommand) -> BuiltinCommand {
    command.palette = true;
    command
}

pub(super) const fn invoke(mut command: BuiltinCommand) -> BuiltinCommand {
    command.invoke = true;
    command
}

/// 組み込み機能の宣言を、外部拡張と同じ公開型へ変換する。
///
/// コアの表をここで一度だけ `StaticChrome` にし、描画側は
/// [`ChromeRegistry`] を通して読む。組み込み専用の別経路を増やさない。
pub fn builtin_chrome() -> &'static StaticChrome {
    static CHROME: std::sync::OnceLock<StaticChrome> = std::sync::OnceLock::new();
    CHROME.get_or_init(|| StaticChrome {
        schema: 1,
        commands: BUILTIN_COMMANDS
            .iter()
            .map(|command| command.declaration())
            .collect(),
        items: CHROME_ITEMS
            .iter()
            .map(|item| item.declaration())
            .collect::<Vec<ChromeItemDeclaration>>(),
        menus: BUILTIN_MENUS
            .iter()
            .map(|menu| menu.declaration())
            .collect::<Vec<MenuDeclaration>>(),
        menu_items: MENU_ITEMS
            .iter()
            .map(|item| item.declaration())
            .collect::<Vec<MenuItemDeclaration>>(),
    })
}

pub fn find_command(id: &str) -> Option<&'static BuiltinCommand> {
    BUILTIN_COMMANDS.iter().find(|command| command.id == id)
}

pub fn command_declaration(id: &str) -> Option<CommandDeclaration> {
    find_command(id).map(|command| command.declaration())
}

pub fn is_invoke_command(id: &str) -> bool {
    find_command(id).is_some_and(|command| command.invoke)
}

pub fn default_shortcuts(id: &str) -> &'static [&'static str] {
    find_command(id).map_or(&[], |command| command.shortcuts)
}

/// 宣言の検証。ID 重複・参照切れ・空アイコンを登録時に拒否する。
pub fn validate() -> Result<(), String> {
    builtin_chrome().validate(CORE_OWNER)?;
    let mut command_ids = std::collections::HashSet::new();
    for command in BUILTIN_COMMANDS {
        command.declaration().validate()?;
        if !command_ids.insert(command.id) {
            return Err(format!("コマンド ID が重複しています: {}", command.id));
        }
    }
    let menus = BUILTIN_MENUS
        .iter()
        .map(|menu| menu.id)
        .collect::<std::collections::HashSet<_>>();
    if BUILTIN_MENUS.len() != menus.len() {
        return Err("メニュー ID が重複しています".into());
    }
    for item in MENU_ITEMS {
        if !menus.contains(&item.menu) {
            return Err(format!("メニュー宣言がありません: {}", item.id));
        }
        if let Some(command) = item.command
            && find_command(command).is_none()
        {
            return Err(format!("メニュー項目のコマンドがありません: {command}"));
        }
    }
    let mut chrome_ids = std::collections::HashSet::new();
    for item in CHROME_ITEMS {
        if !chrome_ids.insert(item.id) {
            return Err(format!("バー項目 ID が重複しています: {}", item.id));
        }
        if let ChromeSlotSource::Command(command) = item.source.declared()
            && command_declaration(command.as_str()).is_none()
        {
            return Err(format!(
                "バー項目のコマンドがありません: {}",
                command.as_str()
            ));
        }
    }
    for item in SETTINGS_MENU_ITEMS {
        if item.enabled
            && item
                .command
                .is_none_or(|command| command_declaration(command).is_none())
        {
            return Err(format!("設定メニューのコマンドがありません: {}", item.id));
        }
    }
    let mut tab_ids = std::collections::HashSet::new();
    for item in TAB_CONTEXT_ITEMS {
        if !tab_ids.insert(item.id) {
            return Err(format!("タブメニュー ID が重複しています: {}", item.id));
        }
    }
    Ok(())
}
