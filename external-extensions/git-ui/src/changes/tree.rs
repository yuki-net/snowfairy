use std::collections::BTreeMap;

#[derive(Default)]
pub(super) struct FileTree {
    children: BTreeMap<String, FileTree>,
    files: Vec<ext_git_contract::GitFileSnapshot>,
}

pub(super) enum FileRow {
    Directory(String, usize),
    File(ext_git_contract::GitFileSnapshot, usize),
}

pub(super) fn file_rows(files: Vec<ext_git_contract::GitFileSnapshot>, tree: bool) -> Vec<FileRow> {
    if !tree {
        return files
            .into_iter()
            .map(|file| FileRow::File(file, 0))
            .collect();
    }
    let mut root = FileTree::default();
    for file in files {
        let mut node = &mut root;
        let components = file.path.split('/').collect::<Vec<_>>();
        for component in &components[..components.len().saturating_sub(1)] {
            node = node.children.entry((*component).to_owned()).or_default();
        }
        node.files.push(file);
    }
    fn append(node: FileTree, depth: usize, rows: &mut Vec<FileRow>) {
        for file in node.files {
            rows.push(FileRow::File(file, depth));
        }
        for (mut label, mut child) in node.children {
            while child.files.is_empty() && child.children.len() == 1 {
                let (name, next) = child.children.into_iter().next().unwrap();
                label.push('/');
                label.push_str(&name);
                child = next;
            }
            rows.push(FileRow::Directory(label, depth));
            append(child, depth + 1, rows);
        }
    }
    let mut rows = Vec::new();
    append(root, 0, &mut rows);
    rows
}
