//! Incremental indexing for large projects
//!
//! This module provides efficient incremental updates by tracking file metadata
//! and only reprocessing files that have actually changed.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::time::SystemTime;
use serde::{Deserialize, Serialize};
use sha2::{Sha256, Digest};
use std::fs;
use std::io::Read;

use crate::parser::Language;
use crate::index::ProjectIndex;
use crate::parallel::ParallelProcessor;
use crate::performance::PROFILER;

/// Metadata for tracking file changes
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct FileMetadata {
    /// SHA256 hash of file content
    pub content_hash: String,
    /// Last modified time (seconds since epoch)
    pub modified_time: u64,
    /// File size in bytes
    pub size: u64,
    /// Detected language
    pub language: Language,
}

impl FileMetadata {
    /// Create metadata for a file
    pub fn from_file(path: &Path) -> anyhow::Result<Self> {
        let metadata = fs::metadata(path)?;
        let size = metadata.len();

        let modified_time = metadata
            .modified()?
            .duration_since(SystemTime::UNIX_EPOCH)?
            .as_secs();

        let content_hash = Self::calculate_hash(path)?;
        let language = Self::detect_language(path);

        Ok(Self {
            content_hash,
            modified_time,
            size,
            language,
        })
    }

    /// Calculate SHA256 hash of file content
    fn calculate_hash(path: &Path) -> anyhow::Result<String> {
        let mut file = fs::File::open(path)?;
        let mut hasher = Sha256::new();
        let mut buffer = [0; 8192]; // 8KB buffer

        loop {
            let bytes_read = file.read(&mut buffer)?;
            if bytes_read == 0 {
                break;
            }
            hasher.update(&buffer[..bytes_read]);
        }

        Ok(format!("{:x}", hasher.finalize()))
    }

    /// Simple language detection based on file extension
    fn detect_language(path: &Path) -> Language {
        match path.extension().and_then(|ext| ext.to_str()) {
            Some("rs") => Language::Rust,
            Some("py") => Language::Python,
            Some("ts") => Language::TypeScript,
            Some("js") => Language::JavaScript,
            Some("go") => Language::Go,
            _ => Language::Other("unknown".to_string()),
        }
    }

    /// Check if this file has changed compared to current state
    pub fn has_changed(&self, current_path: &Path) -> anyhow::Result<bool> {
        // Quick check: if file doesn't exist, it's definitely changed (deleted)
        if !current_path.exists() {
            return Ok(true);
        }

        let current_metadata = fs::metadata(current_path)?;

        // Quick checks first (avoid expensive hash calculation if possible)
        if self.size != current_metadata.len() {
            return Ok(true);
        }

        let current_modified = current_metadata
            .modified()?
            .duration_since(SystemTime::UNIX_EPOCH)?
            .as_secs();

        if self.modified_time != current_modified {
            // Time changed, but let's verify with hash (time might change due to tools)
            let current_hash = Self::calculate_hash(current_path)?;
            return Ok(self.content_hash != current_hash);
        }

        // Size and time match, assume no change (avoid expensive hash)
        Ok(false)
    }
}

/// Represents changes detected between current state and stored metadata
#[derive(Debug, Default)]
pub struct ChangeSet {
    /// Files that are new (not in previous index)
    pub new_files: Vec<PathBuf>,
    /// Files that have been modified
    pub modified_files: Vec<PathBuf>,
    /// Files that have been deleted
    pub deleted_files: Vec<PathBuf>,
}

impl ChangeSet {
    /// Check if there are any changes
    pub fn is_empty(&self) -> bool {
        self.new_files.is_empty() && self.modified_files.is_empty() && self.deleted_files.is_empty()
    }

    /// Total number of changed files
    pub fn total_changes(&self) -> usize {
        self.new_files.len() + self.modified_files.len() + self.deleted_files.len()
    }
}

/// Persistence layer for storing and loading file metadata
pub struct MetadataPersistence;

impl MetadataPersistence {
    /// Save metadata to disk
    pub fn save(metadata: &HashMap<PathBuf, FileMetadata>, path: &Path) -> anyhow::Result<()> {
        let _guard = PROFILER.start("save_metadata");

        let json = serde_json::to_string_pretty(metadata)?;
        fs::write(path, json)?;

        Ok(())
    }

    /// Load metadata from disk
    pub fn load(path: &Path) -> anyhow::Result<HashMap<PathBuf, FileMetadata>> {
        let _guard = PROFILER.start("load_metadata");

        if !path.exists() {
            return Ok(HashMap::new());
        }

        let json = fs::read_to_string(path)?;
        let metadata = serde_json::from_str(&json)?;

        Ok(metadata)
    }

    /// Get the default metadata file path for a project
    pub fn default_path(project_path: &Path) -> PathBuf {
        project_path.join(".claude_index_metadata.json")
    }
}

/// Core incremental processor
pub struct IncrementalProcessor {
    parallel_processor: ParallelProcessor,
}

impl IncrementalProcessor {
    /// Create a new incremental processor
    pub fn new() -> Self {
        Self {
            parallel_processor: ParallelProcessor::new(),
        }
    }

    /// Detect changes between current project state and stored metadata
    pub fn detect_changes(
        &self,
        project_path: &Path,
        stored_metadata: &HashMap<PathBuf, FileMetadata>,
    ) -> anyhow::Result<ChangeSet> {
        let _guard = PROFILER.start("detect_changes");

        let mut changeset = ChangeSet::default();
        let mut current_files = std::collections::HashSet::new();

        // Scan current project files
        for entry in walkdir::WalkDir::new(project_path) {
            let entry = entry?;
            let path = entry.path();

            if !entry.file_type().is_file() {
                continue;
            }

            // Skip files we don't process
            if !self.parallel_processor.should_process_file(path) {
                continue;
            }

            let relative_path = path.strip_prefix(project_path)?.to_path_buf();
            current_files.insert(relative_path.clone());

            match stored_metadata.get(&relative_path) {
                Some(stored_meta) => {
                    // File exists in metadata, check if changed
                    if stored_meta.has_changed(path)? {
                        changeset.modified_files.push(relative_path);
                    }
                }
                None => {
                    // New file
                    changeset.new_files.push(relative_path);
                }
            }
        }

        // Find deleted files
        for stored_path in stored_metadata.keys() {
            if !current_files.contains(stored_path) {
                changeset.deleted_files.push(stored_path.clone());
            }
        }

        Ok(changeset)
    }

    /// Process only the changed files incrementally
    pub fn process_incremental(
        &self,
        project_path: &Path,
        changeset: &ChangeSet,
        mut existing_index: ProjectIndex,
        stored_metadata: &HashMap<PathBuf, FileMetadata>,
    ) -> anyhow::Result<(ProjectIndex, HashMap<PathBuf, FileMetadata>)> {
        let _guard = PROFILER.start("process_incremental");

        let mut updated_metadata = stored_metadata.clone();

        // Remove deleted files from index and metadata
        for deleted_path in &changeset.deleted_files {
            let full_path = project_path.join(deleted_path);
            existing_index.remove_file(&full_path);
            updated_metadata.remove(deleted_path);
        }

        // Process new and modified files
        let mut files_to_process = Vec::new();
        files_to_process.extend(&changeset.new_files);
        files_to_process.extend(&changeset.modified_files);

        if !files_to_process.is_empty() {
            let full_paths: Vec<PathBuf> = files_to_process
                .iter()
                .map(|rel_path| project_path.join(rel_path))
                .collect();

            // Process changed files in parallel
            let parsed_files = self.parallel_processor.process_files(&full_paths)?;

            // Update index with new/modified files
            for parsed_file in parsed_files {
                let relative_path = parsed_file.path.strip_prefix(project_path)?.to_path_buf();

                // Update metadata
                let metadata = FileMetadata::from_file(&parsed_file.path)?;
                updated_metadata.insert(relative_path, metadata);

                // Update index
                existing_index.add_file(parsed_file);
            }
        }

        Ok((existing_index, updated_metadata))
    }

    /// Full incremental update workflow
    pub fn update_incremental(
        &self,
        project_path: &Path,
        index_path: &Path,
    ) -> anyhow::Result<(ProjectIndex, HashMap<PathBuf, FileMetadata>)> {
        let _guard = PROFILER.start("update_incremental");

        let metadata_path = MetadataPersistence::default_path(project_path);

        // Load existing metadata and index
        let stored_metadata = MetadataPersistence::load(&metadata_path)?;
        let existing_index = if index_path.exists() {
            ProjectIndex::from_json(&fs::read_to_string(index_path)?)?
        } else {
            ProjectIndex::new(project_path)
        };

        // Detect changes
        let changeset = self.detect_changes(project_path, &stored_metadata)?;

        println!("📊 Incremental update detected:");
        println!("   🆕 New files: {}", changeset.new_files.len());
        println!("   📝 Modified files: {}", changeset.modified_files.len());
        println!("   🗑️  Deleted files: {}", changeset.deleted_files.len());

        if changeset.is_empty() {
            println!("✅ No changes detected, index is up to date");
            return Ok((existing_index, stored_metadata));
        }

        // Process incrementally
        let (updated_index, updated_metadata) = self.process_incremental(
            project_path,
            &changeset,
            existing_index,
            &stored_metadata,
        )?;

        // Save updated metadata
        MetadataPersistence::save(&updated_metadata, &metadata_path)?;

        println!("✅ Incremental update completed: {} files processed", changeset.total_changes());

        Ok((updated_index, updated_metadata))
    }

    /// Force a full rebuild (useful when metadata is corrupted or as fallback)
    pub fn rebuild_full(
        &self,
        project_path: &Path,
    ) -> anyhow::Result<(ProjectIndex, HashMap<PathBuf, FileMetadata>)> {
        let _guard = PROFILER.start("rebuild_full");

        println!("🔄 Performing full project rebuild...");

        // Process entire project
        let result = self.parallel_processor.process_project(project_path)?;

        // Build metadata for all processed files
        // Note: We need to process files again to get metadata since we only have the index
        let mut metadata = HashMap::new();

        // Get all files that were processed by walking the project again
        for entry in walkdir::WalkDir::new(project_path) {
            let entry = entry?;
            let path = entry.path();

            if !entry.file_type().is_file() {
                continue;
            }

            if !self.parallel_processor.should_process_file(path) {
                continue;
            }

            let relative_path = path.strip_prefix(project_path)?.to_path_buf();
            let file_metadata = FileMetadata::from_file(path)?;
            metadata.insert(relative_path, file_metadata);
        }

        // Save metadata
        let metadata_path = MetadataPersistence::default_path(project_path);
        MetadataPersistence::save(&metadata, &metadata_path)?;

        println!("✅ Full rebuild completed: {} files processed", result.metrics.total_files_parsed);

        Ok((result.index, metadata))
    }
}

impl Default for IncrementalProcessor {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::TempDir;
    use std::fs;

    #[test]
    fn test_file_metadata_creation() {
        let temp_dir = TempDir::new().unwrap();
        let file_path = temp_dir.path().join("test.rs");
        fs::write(&file_path, "fn main() {}").unwrap();

        let metadata = FileMetadata::from_file(&file_path).unwrap();

        assert_eq!(metadata.language, Language::Rust);
        assert!(metadata.size >= 11); // Length of "fn main() {}" (may include newline)
        assert!(!metadata.content_hash.is_empty());
    }

    #[test]
    fn test_change_detection() {
        let temp_dir = TempDir::new().unwrap();
        let file_path = temp_dir.path().join("test.py");

        // Create initial file
        fs::write(&file_path, "print('hello')").unwrap();
        let initial_metadata = FileMetadata::from_file(&file_path).unwrap();

        // File hasn't changed
        assert!(!initial_metadata.has_changed(&file_path).unwrap());

        // Modify file
        fs::write(&file_path, "print('modified')").unwrap();
        assert!(initial_metadata.has_changed(&file_path).unwrap());

        // Delete file
        fs::remove_file(&file_path).unwrap();
        assert!(initial_metadata.has_changed(&file_path).unwrap());
    }

    #[test]
    fn test_metadata_persistence() {
        let temp_dir = TempDir::new().unwrap();
        let metadata_path = temp_dir.path().join("metadata.json");

        let mut metadata = HashMap::new();
        metadata.insert(
            PathBuf::from("test.rs"),
            FileMetadata {
                content_hash: "abc123".to_string(),
                modified_time: 1234567890,
                size: 100,
                language: Language::Rust,
            },
        );

        // Save and load
        MetadataPersistence::save(&metadata, &metadata_path).unwrap();
        let loaded = MetadataPersistence::load(&metadata_path).unwrap();

        assert_eq!(metadata, loaded);
    }

    #[test]
    fn test_changeset_detection() {
        let temp_dir = TempDir::new().unwrap();
        let project_path = temp_dir.path();

        // Create initial files
        fs::write(project_path.join("existing.rs"), "fn existing() {}").unwrap();
        fs::write(project_path.join("modified.rs"), "fn old() {}").unwrap();

        let processor = IncrementalProcessor::new();

        // Build initial metadata
        let mut stored_metadata = HashMap::new();
        stored_metadata.insert(
            PathBuf::from("existing.rs"),
            FileMetadata::from_file(&project_path.join("existing.rs")).unwrap(),
        );
        stored_metadata.insert(
            PathBuf::from("modified.rs"),
            FileMetadata::from_file(&project_path.join("modified.rs")).unwrap(),
        );
        stored_metadata.insert(
            PathBuf::from("deleted.rs"),
            FileMetadata {
                content_hash: "fake".to_string(),
                modified_time: 0,
                size: 0,
                language: Language::Rust,
            },
        );

        // Modify file and add new file
        fs::write(project_path.join("modified.rs"), "fn new() {}").unwrap();
        fs::write(project_path.join("new.rs"), "fn brand_new() {}").unwrap();

        let changeset = processor.detect_changes(project_path, &stored_metadata).unwrap();

        assert_eq!(changeset.new_files.len(), 1);
        assert!(changeset.new_files.contains(&PathBuf::from("new.rs")));

        assert_eq!(changeset.modified_files.len(), 1);
        assert!(changeset.modified_files.contains(&PathBuf::from("modified.rs")));

        assert_eq!(changeset.deleted_files.len(), 1);
        assert!(changeset.deleted_files.contains(&PathBuf::from("deleted.rs")));
    }
}