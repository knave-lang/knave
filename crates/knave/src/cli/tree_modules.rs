use super::tree_file::TreeFile;

pub struct TreeModules {
    pub files: Vec<TreeFile>,
    pub hidden_folders: Vec<String>,
    pub project_files: Vec<String>,
}
