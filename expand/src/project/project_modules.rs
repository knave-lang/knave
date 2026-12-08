use super::module_file::ModuleFile;

#[derive(Debug)]
pub struct ProjectModules {
    pub entry: ModuleFile,
    pub library_root: ModuleFile,
}
