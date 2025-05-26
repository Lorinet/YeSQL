use std::fmt::{Debug, Formatter};
use std::fs::{File, FileType};
use std::io::{BufRead, BufReader, Read};
use std::path::Path;
use std::{env, ops};
use trie::Trie;

/// Wrapper around a Trie of input suggestions, extended with purpose specific functionality.
/// The trie's associated value type is TokenSuggestions, which makes it recursive. This is used for
/// having suggestions following separate parts of commands in independent tries, for saving memory and
/// clearly separating subcommands and switches from other subcommands and switches.
/// The structure also has the options for dynamically including files and folders from current working
/// directory into the suggestions trie following a specific command or subcommand.
#[derive(Clone)]
pub struct TokenSuggestions {
    files: bool,
    folders: bool,
    words: Trie<Box<TokenSuggestions>>,
    combined: Trie<Box<TokenSuggestions>>,
}

impl Debug for TokenSuggestions {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.debug_format(0))
    }
}

impl Default for TokenSuggestions {
    /// Constructs an empty suggestions trie
    fn default() -> Self {
        TokenSuggestions {
            files: false,
            folders: false,
            words: Trie::default(),
            combined: Trie::default(),
        }
    }
}

impl ops::BitOrAssign for TokenSuggestions {
    /// The |= operator is used to merge another suggestions trie into the current one.
    fn bitor_assign(&mut self, rhs: Self) {
        self.files |= rhs.files;
        self.folders |= rhs.folders;
        self.words.merge(rhs.words);
    }
}

impl TokenSuggestions {
    /// Recursively loads a suggestions trie from a file
    pub fn from_file(current_folder: &Path, path: &Path) -> anyhow::Result<TokenSuggestions> {
        let path = &*current_folder.join(path);
        let file = File::open(path)?;
        let reader = BufReader::new(file);
        let mut result = TokenSuggestions::default();
        for line in reader.lines() {
            let line = line?;
            let split = line.split(" ").collect::<Vec<&str>>();
            match &split.len() {
                1 => result |= Self::from_token(path.parent().unwrap(), split[0]),
                2 => {
                    result.words.insert(
                        split[0],
                        Box::new(Self::from_token(current_folder, split[1])),
                    );
                }
                _ => {}
            }
        }
        Ok(result)
    }

    /// Loads and appends suggestions from a token string, usually a line or part of a line in a suggestions file
    fn from_token(current_folder: &Path, token: &str) -> TokenSuggestions {
        let mut result = TokenSuggestions::default();
        match token {
            "$FILES" => result.files = true,
            "$FOLDERS" => result.folders = true,
            "$FILES_FOLDERS" => {
                result.files = true;
                result.folders = true;
            }
            other => {
                match other.find("$") {
                    Some(pos) => {
                        let sugs_file = Path::new(&other[pos + 1..]);
                        result = Self::from_file(current_folder, sugs_file)
                            .expect(format!("file not found: {}", sugs_file.display()).as_str());
                    }
                    None => {
                        result
                            .words
                            .insert(other, Box::new(TokenSuggestions::default()));
                    }
                };
            }
        }
        result
    }

    /// Merges a trie with the trie contained in self.
    pub fn merge(&mut self, trie: Trie<Box<TokenSuggestions>>) {
        self.words.merge(trie);
    }

    /// Gets a bool indicating whether to include files in the trie
    pub fn files(&self) -> bool {
        self.files
    }

    /// Gets a bool indicating whether to include folders in the trie
    pub fn folders(&self) -> bool {
        self.folders
    }

    /// Gets a reference to the contained fixed suggestions trie
    pub fn words(&self) -> &Trie<Box<TokenSuggestions>> {
        &self.words
    }

    /// Gets the merged suggestions trie containing both fixed suggestions and files/folders from current working directory as needed
    pub fn suggestion_trie(&self) -> Trie<Box<TokenSuggestions>> {
        let mut trie = Trie::default();
        for (word, _) in self.words().iter() {
            trie.insert(word.as_str(), Box::new(TokenSuggestions::default()));
        }
        trie.merge(self.get_files_folders_trie());
        trie
    }

    /// Gets trie containing files/folders from current working directory if needed
    fn get_files_folders_trie(&self) -> Trie<Box<TokenSuggestions>> {
        let mut trie = Trie::new();
        if let Ok(dir) = env::current_dir() {
            for file in walkdir::WalkDir::new(dir).min_depth(1).max_depth(1) {
                if let Ok(ent) = file {
                    if self.files && ent.file_type().is_file() {
                        trie.insert(
                            ent.file_name().to_str().unwrap(),
                            Box::new(TokenSuggestions::default()),
                        );
                    }
                    if self.folders && ent.file_type().is_dir() {
                        trie.insert(
                            ent.file_name().to_str().unwrap(),
                            Box::new(TokenSuggestions::default()),
                        );
                    }
                }
            }
        }
        trie
    }

    /// Displays suggestions trie to console, used for easier debugging
    pub(crate) fn debug_format(&self, level: usize) -> String {
        let mut indent = String::new();
        for _ in 0..level * 4 {
            indent += " ";
        }
        let indent_more = indent.clone() + "    ";
        let mut result = format!(
            "{indent}[\n{indent_more}files: {},\n{indent_more}folders: {},\n",
            self.files(),
            self.folders()
        );
        for (word, token) in self.words().iter() {
            result += format!(
                "{indent_more}{}:\n{},\n",
                word,
                token.debug_format(level + 1)
            )
            .as_str();
        }
        result += format!("{indent}]").as_str();
        return result;
    }
}
