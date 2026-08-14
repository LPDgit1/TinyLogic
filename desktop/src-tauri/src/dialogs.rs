//! Native file-picker commands used by the local desktop shell.

use tauri_plugin_dialog::DialogExt;

use crate::service::{command_error, ServiceResult};

#[derive(Clone, Copy)]
enum DialogKind {
    Workspace,
    PortableLogic,
    Markdown,
    Csv,
}

impl DialogKind {
    fn parse(value: &str) -> ServiceResult<Self> {
        match value {
            "workspace" => Ok(Self::Workspace),
            "logic" => Ok(Self::PortableLogic),
            "markdown" => Ok(Self::Markdown),
            "csv" => Ok(Self::Csv),
            _ => Err(command_error(
                "unknownFileDialogKind",
                format!("unknown file-dialog kind '{value}'"),
            )),
        }
    }

    const fn filter(self) -> (&'static str, &'static [&'static str]) {
        match self {
            Self::Workspace => ("TinyLogic workspace", &["tinylogic"]),
            Self::PortableLogic => ("TinyLogic portable logic", &["tinylogic-logic"]),
            Self::Markdown => ("Markdown report", &["md"]),
            Self::Csv => ("CSV data", &["csv"]),
        }
    }
}

pub async fn pick_open_path_service(
    app: tauri::AppHandle,
    kind: String,
) -> ServiceResult<Option<String>> {
    let kind = DialogKind::parse(&kind)?;
    let (label, extensions) = kind.filter();
    let selected = app
        .dialog()
        .file()
        .add_filter(label, extensions)
        .blocking_pick_file();
    selected.map(path_string).transpose()
}

pub async fn pick_save_path_service(
    app: tauri::AppHandle,
    kind: String,
    suggested_name: String,
) -> ServiceResult<Option<String>> {
    let kind = DialogKind::parse(&kind)?;
    let (label, extensions) = kind.filter();
    let mut picker = app.dialog().file().add_filter(label, extensions);
    if !suggested_name.trim().is_empty() {
        picker = picker.set_file_name(suggested_name);
    }
    picker.blocking_save_file().map(path_string).transpose()
}

fn path_string(path: tauri_plugin_dialog::FilePath) -> ServiceResult<String> {
    path.into_path()
        .map(|path| path.to_string_lossy().into_owned())
        .map_err(|error| {
            command_error(
                "nonLocalFilePath",
                format!("the selected item is not a local filesystem path: {error}"),
            )
        })
}
