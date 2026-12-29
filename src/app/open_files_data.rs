use std::path::Path;

#[derive(Clone, Default)]
pub struct OpenFilesData {
    file_paths: Vec<String>,
    file_contents: Vec<String>,
    currently_selected_file_index: usize,
}

impl OpenFilesData {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn open_file(&mut self, file_path: &str) -> Result<(), String> {
        if self.file_paths.iter().any(|path| path == file_path) {
            return Err(format!("File {} already opened", file_path));
        }
        let metadata = Path::new(file_path)
            .metadata()
            .map_err(|err| format!("{}: {}", file_path, err))?;
        if !metadata.is_file() {
            return Err(format!("{} is not a regular file", file_path));
        }
        let content =
            std::fs::read_to_string(file_path).map_err(|err| format!("{}: {}", file_path, err))?;
        self.file_paths.push(file_path.to_owned());
        self.file_contents.push(content);
        self.currently_selected_file_index = self.file_paths.len() - 1;
        Ok(())
    }

    pub fn close_file(&mut self) -> Result<(), String> {
        if self.file_paths.is_empty() {
            return Err("No file to close".to_owned());
        }
        self.file_paths.remove(self.currently_selected_file_index);
        self.file_contents
            .remove(self.currently_selected_file_index);
        self.select_previous_file();
        Ok(())
    }

    pub fn get_open_file_paths(&self) -> &Vec<String> {
        &self.file_paths
    }

    pub fn get_open_file_names(&self) -> Vec<String> {
        self.file_paths
            .iter()
            .map(|file_path| file_path.split("/").last().unwrap().to_owned())
            .collect::<Vec<String>>()
    }

    pub fn get_open_file_contents(&self) -> &Vec<String> {
        &self.file_contents
    }

    pub fn get_currently_selected_file_content(&self) -> String {
        if self.currently_selected_file_index < self.file_contents.len() {
            self.file_contents[self.currently_selected_file_index].clone()
        } else {
            "".to_owned()
        }
    }

    pub fn replace_currently_selected_file_content(&mut self, new_content: &str) {
        self.ensure_buffer();
        self.file_contents[self.currently_selected_file_index] = new_content.to_owned();
    }

    fn ensure_buffer(&mut self) {
        if self.file_paths.is_empty() {
            self.file_paths
                .push(names::Generator::default().next().unwrap());
            self.file_contents.push(String::new());
        }
    }

    pub fn get_currently_selected_file_path(&self) -> String {
        self.file_paths
            .get(self.currently_selected_file_index)
            .cloned()
            .unwrap_or_else(|| "Untitled".to_owned())
    }

    pub fn get_currently_selected_file_name(&mut self) -> String {
        let path = self.get_currently_selected_file_path();
        path.split("/").last().unwrap().to_owned()
    }

    pub fn select_next_file(&mut self) {
        if !self.file_contents.is_empty() {
            self.currently_selected_file_index =
                (self.currently_selected_file_index + 1) % self.file_contents.len();
        } else {
            self.currently_selected_file_index = 0;
        }
    }

    pub fn select_previous_file(&mut self) {
        if !self.file_contents.is_empty() {
            self.currently_selected_file_index =
                (self.currently_selected_file_index + self.file_paths.len() - 1)
                    % self.file_paths.len();
        } else {
            self.currently_selected_file_index = 0;
        }
    }

    pub fn save_file(&mut self) -> Result<(), String> {
        self.ensure_buffer();
        let path = &self.file_paths[self.currently_selected_file_index];
        std::fs::write(
            path,
            &self.file_contents[self.currently_selected_file_index],
        )
        .map_err(|e| format!("Error while writing file {}: {}", path, e))
    }
}
