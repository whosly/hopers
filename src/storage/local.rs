//! 本地文件系统存储后端

use async_trait::async_trait;
use std::path::PathBuf;
use tokio::io::AsyncWriteExt;

use super::{StorageBackend, StorageType};
use crate::utils::AppError;

/// 本地文件系统存储
///
/// 键按 `/` 分隔，映射到存储根目录下的实际文件路径。
pub struct LocalStorage {
    root: PathBuf,
}

impl LocalStorage {
    /// 以指定根目录创建本地存储
    pub fn new(root: impl Into<PathBuf>) -> Self {
        Self { root: root.into() }
    }

    /// 把键解析为根目录下的绝对路径
    ///
    /// 键虽然由内部按哈希生成，仍需校验解析结果落在根目录内，
    /// 防止 `..` 等成分逃逸出存储范围。
    fn resolve(&self, key: &str) -> Result<PathBuf, AppError> {
        let normalized = key.trim_start_matches('/');

        if normalized.is_empty() {
            return Err(AppError::Internal("存储键不能为空".to_string()));
        }

        // 逐段校验，拒绝任何越界成分
        for segment in normalized.split('/') {
            if segment.is_empty() || segment == "." || segment == ".." {
                return Err(AppError::Internal(format!("非法的存储键: {key}")));
            }
        }

        let path = self.root.join(normalized);

        // 归一化后必须仍在根目录内
        let canonical_root = self
            .root
            .canonicalize()
            .unwrap_or_else(|_| self.root.clone());
        let canonical_path = path
            .canonicalize()
            .unwrap_or_else(|_| canonical_root.join(normalized));

        if !canonical_path.starts_with(&canonical_root) {
            return Err(AppError::Internal(format!("存储键越界: {key}")));
        }

        Ok(path)
    }
}

#[async_trait]
impl StorageBackend for LocalStorage {
    fn storage_type(&self) -> StorageType {
        StorageType::Local
    }

    async fn initialize(&self) -> Result<(), AppError> {
        tokio::fs::create_dir_all(&self.root)
            .await
            .map_err(|e| AppError::Internal(format!("创建存储目录失败: {e}")))?;
        Ok(())
    }

    async fn put(&self, key: &str, data: &[u8]) -> Result<(), AppError> {
        let path = self.resolve(key)?;

        if let Some(parent) = path.parent() {
            tokio::fs::create_dir_all(parent)
                .await
                .map_err(|e| AppError::Internal(format!("创建存储目录失败: {e}")))?;
        }

        // 写入后主动落盘：原实现用 File::create + sync_all，
        // 这里保留同等语义，避免进程异常退出时留下只有页缓存的半截文件
        let mut file = tokio::fs::File::create(&path)
            .await
            .map_err(|e| AppError::Internal(format!("创建存储文件失败: {e}")))?;

        file.write_all(data)
            .await
            .map_err(|e| AppError::Internal(format!("写入存储文件失败: {e}")))?;

        file.sync_all()
            .await
            .map_err(|e| AppError::Internal(format!("同步存储文件失败: {e}")))?;

        Ok(())
    }

    async fn get(&self, key: &str) -> Result<Vec<u8>, AppError> {
        let path = self.resolve(key)?;

        tokio::fs::read(&path).await.map_err(|e| match e.kind() {
            std::io::ErrorKind::NotFound => AppError::FileNotFound,
            _ => AppError::Internal(format!("读取存储文件失败: {e}")),
        })
    }

    async fn delete(&self, key: &str) -> Result<(), AppError> {
        let path = self.resolve(key)?;

        match tokio::fs::remove_file(&path).await {
            Ok(_) => Ok(()),
            // 不存在视为已删除
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
            Err(e) => Err(AppError::Internal(format!("删除存储文件失败: {e}"))),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::LocalStorage;
    use crate::storage::StorageBackend;
    use crate::utils::AppError;

    /// 为每个用例准备独立的临时存储根目录
    fn temp_root(name: &str) -> std::path::PathBuf {
        let root = std::env::temp_dir().join(format!("hopers-storage-{name}"));
        let _ = std::fs::remove_dir_all(&root);
        root
    }

    #[tokio::test]
    async fn writes_and_reads_back_object() {
        let root = temp_root("roundtrip");
        let storage = LocalStorage::new(&root);
        storage.initialize().await.expect("初始化存储失败");

        storage
            .put("ab/cd/hash.png", b"hello")
            .await
            .expect("写入失败");

        // 分片目录被自动创建
        assert!(root.join("ab/cd/hash.png").exists());

        let data = storage.get("ab/cd/hash.png").await.expect("读取失败");
        assert_eq!(data, b"hello");
    }

    #[tokio::test]
    async fn overwrites_existing_key() {
        let root = temp_root("overwrite");
        let storage = LocalStorage::new(&root);
        storage.initialize().await.expect("初始化存储失败");

        storage
            .put("a/b.png", b"first")
            .await
            .expect("首次写入失败");
        storage
            .put("a/b.png", b"second")
            .await
            .expect("覆盖写入失败");

        let data = storage.get("a/b.png").await.expect("读取失败");
        assert_eq!(data, b"second");
    }

    #[tokio::test]
    async fn reading_missing_key_reports_not_found() {
        let root = temp_root("missing");
        let storage = LocalStorage::new(&root);
        storage.initialize().await.expect("初始化存储失败");

        let result = storage.get("not/exists.png").await;
        assert!(matches!(result, Err(AppError::FileNotFound)));
    }

    #[tokio::test]
    async fn deleting_missing_key_succeeds() {
        let root = temp_root("delete-missing");
        let storage = LocalStorage::new(&root);
        storage.initialize().await.expect("初始化存储失败");

        storage
            .delete("not/exists.png")
            .await
            .expect("删除不存在的键应返回成功");
    }

    #[tokio::test]
    async fn deleting_object_removes_file() {
        let root = temp_root("delete");
        let storage = LocalStorage::new(&root);
        storage.initialize().await.expect("初始化存储失败");

        storage.put("a/b.png", b"data").await.expect("写入失败");
        storage.delete("a/b.png").await.expect("删除失败");

        assert!(!root.join("a/b.png").exists());
    }

    /// 键里的越界成分必须在写入前被拒绝，不能落到存储根目录之外
    #[tokio::test]
    async fn rejects_keys_escaping_storage_root() {
        let root = temp_root("traversal");
        let storage = LocalStorage::new(&root);
        storage.initialize().await.expect("初始化存储失败");

        for key in ["../outside.txt", "a/../../outside.txt", "a/../b.txt"] {
            let result = storage.put(key, b"payload").await;
            assert!(result.is_err(), "键 {key} 应被拒绝，实际写入成功");
        }

        assert!(!root.parent().unwrap().join("outside.txt").exists());
    }

    #[tokio::test]
    async fn rejects_empty_and_dot_segments() {
        let root = temp_root("invalid-key");
        let storage = LocalStorage::new(&root);
        storage.initialize().await.expect("初始化存储失败");

        for key in ["", "/", "a//b.png", "a/./b.png", "."] {
            let result = storage.put(key, b"payload").await;
            assert!(result.is_err(), "键 {key} 应被拒绝");
        }
    }
}
