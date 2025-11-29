//! 数据库操作模块
//! 提供基于 JSON 文件的记忆数据持久化存储

use crate::memory::{MemoryData, MemoryStore};
use anyhow::{Context, Result};
use std::fs;
use std::path::{Path, PathBuf};
use uuid::Uuid;

/// 数据库操作类
/// 负责记忆数据的持久化存储和读取
pub struct MemoryDatabase {
    /// 数据文件路径
    data_path: PathBuf,
    /// 内存中的数据存储
    store: MemoryStore,
}

impl MemoryDatabase {
    /// 创建新的数据库实例
    /// 
    /// # Arguments
    /// * `data_dir` - 数据目录路径（如 "data"）
    /// 
    /// # Returns
    /// * `Result<Self>` - 数据库实例或错误
    pub fn new<P: AsRef<Path>>(data_dir: P) -> Result<Self> {
        let data_path = data_dir.as_ref().join("memories.json");
        
        // 确保数据目录存在
        if let Some(parent) = data_path.parent() {
            fs::create_dir_all(parent)
                .with_context(|| format!("无法创建数据目录: {:?}", parent))?;
        }

        // 加载现有数据或创建空存储
        let store = if data_path.exists() {
            let content = fs::read_to_string(&data_path)
                .with_context(|| format!("无法读取数据文件: {:?}", data_path))?;
            serde_json::from_str(&content)
                .with_context(|| "无法解析 JSON 数据")?
        } else {
            MemoryStore::new()
        };

        Ok(Self { data_path, store })
    }

    /// 保存数据到文件
    fn save(&self) -> Result<()> {
        let json = serde_json::to_string_pretty(&self.store)
            .with_context(|| "无法序列化数据")?;
        fs::write(&self.data_path, json)
            .with_context(|| format!("无法写入数据文件: {:?}", self.data_path))?;
        Ok(())
    }

    /// 重新加载数据
    pub fn reload(&mut self) -> Result<()> {
        if self.data_path.exists() {
            let content = fs::read_to_string(&self.data_path)
                .with_context(|| format!("无法读取数据文件: {:?}", self.data_path))?;
            self.store = serde_json::from_str(&content)
                .with_context(|| "无法解析 JSON 数据")?;
        }
        Ok(())
    }

    // ==================== 增（Create）====================

    /// 添加新记忆
    /// 
    /// # Arguments
    /// * `token` - 用户 Token
    /// * `content` - 记忆内容
    /// 
    /// # Returns
    /// * `Result<Uuid>` - 新创建的记忆 ID
    pub fn create_memory(&mut self, token: &str, content: String) -> Result<Uuid> {
        let memory = MemoryData::new(content);
        let id = memory.memory_id;
        self.store.add_memory(token, memory);
        self.save()?;
        Ok(id)
    }

    /// 添加带标签的新记忆
    /// 
    /// # Arguments
    /// * `token` - 用户 Token
    /// * `content` - 记忆内容
    /// * `tags` - 标签列表
    /// 
    /// # Returns
    /// * `Result<Uuid>` - 新创建的记忆 ID
    pub fn create_memory_with_tags(
        &mut self,
        token: &str,
        content: String,
        tags: Vec<String>,
    ) -> Result<Uuid> {
        let memory = MemoryData::with_tags(content, tags);
        let id = memory.memory_id;
        self.store.add_memory(token, memory);
        self.save()?;
        Ok(id)
    }

    // ==================== 删（Delete）====================

    /// 删除指定记忆
    /// 
    /// # Arguments
    /// * `token` - 用户 Token
    /// * `memory_id` - 记忆 ID
    /// 
    /// # Returns
    /// * `Result<Option<MemoryData>>` - 被删除的记忆数据（如果存在）
    pub fn delete_memory(&mut self, token: &str, memory_id: &Uuid) -> Result<Option<MemoryData>> {
        let removed = self.store.remove_memory(token, memory_id);
        if removed.is_some() {
            self.save()?;
        }
        Ok(removed)
    }

    /// 删除指定 Token 的所有记忆
    /// 
    /// # Arguments
    /// * `token` - 用户 Token
    /// 
    /// # Returns
    /// * `Result<Option<Vec<MemoryData>>>` - 被删除的所有记忆数据
    pub fn delete_all_memories(&mut self, token: &str) -> Result<Option<Vec<MemoryData>>> {
        let removed = self.store.clear_memories(token);
        if removed.is_some() {
            self.save()?;
        }
        Ok(removed)
    }

    // ==================== 改（Update）====================

    /// 更新记忆内容
    /// 
    /// # Arguments
    /// * `token` - 用户 Token
    /// * `memory_id` - 记忆 ID
    /// * `new_content` - 新的记忆内容
    /// 
    /// # Returns
    /// * `Result<bool>` - 是否更新成功
    pub fn update_memory_content(
        &mut self,
        token: &str,
        memory_id: &Uuid,
        new_content: String,
    ) -> Result<bool> {
        if let Some(memory) = self.store.get_memory_mut(token, memory_id) {
            memory.update_content(new_content);
            self.save()?;
            Ok(true)
        } else {
            Ok(false)
        }
    }

    /// 为记忆添加标签
    /// 
    /// # Arguments
    /// * `token` - 用户 Token
    /// * `memory_id` - 记忆 ID
    /// * `tag` - 要添加的标签
    /// 
    /// # Returns
    /// * `Result<bool>` - 是否添加成功
    pub fn add_memory_tag(
        &mut self,
        token: &str,
        memory_id: &Uuid,
        tag: String,
    ) -> Result<bool> {
        if let Some(memory) = self.store.get_memory_mut(token, memory_id) {
            memory.add_tag(tag);
            self.save()?;
            Ok(true)
        } else {
            Ok(false)
        }
    }

    /// 为记忆添加元数据
    /// 
    /// # Arguments
    /// * `token` - 用户 Token
    /// * `memory_id` - 记忆 ID
    /// * `key` - 元数据键
    /// * `value` - 元数据值
    /// 
    /// # Returns
    /// * `Result<bool>` - 是否添加成功
    pub fn add_memory_metadata(
        &mut self,
        token: &str,
        memory_id: &Uuid,
        key: String,
        value: String,
    ) -> Result<bool> {
        if let Some(memory) = self.store.get_memory_mut(token, memory_id) {
            memory.add_metadata(key, value);
            self.save()?;
            Ok(true)
        } else {
            Ok(false)
        }
    }

    // ==================== 查（Read）====================

    /// 获取指定记忆
    /// 
    /// # Arguments
    /// * `token` - 用户 Token
    /// * `memory_id` - 记忆 ID
    /// 
    /// # Returns
    /// * `Option<&MemoryData>` - 记忆数据引用（如果存在）
    pub fn get_memory(&self, token: &str, memory_id: &Uuid) -> Option<&MemoryData> {
        self.store.get_memory(token, memory_id)
    }

    /// 获取指定 Token 的所有记忆
    /// 
    /// # Arguments
    /// * `token` - 用户 Token
    /// 
    /// # Returns
    /// * `Option<&Vec<MemoryData>>` - 记忆列表引用（如果存在）
    pub fn get_all_memories(&self, token: &str) -> Option<&Vec<MemoryData>> {
        self.store.get_memories(token)
    }

    /// 按标签搜索记忆
    /// 
    /// # Arguments
    /// * `token` - 用户 Token
    /// * `tag` - 标签
    /// 
    /// # Returns
    /// * `Vec<&MemoryData>` - 匹配的记忆列表
    pub fn search_by_tag(&self, token: &str, tag: &str) -> Vec<&MemoryData> {
        self.store.search_by_tag(token, tag)
    }

    /// 按内容关键词搜索记忆
    /// 
    /// # Arguments
    /// * `token` - 用户 Token
    /// * `keyword` - 关键词
    /// 
    /// # Returns
    /// * `Vec<&MemoryData>` - 匹配的记忆列表
    pub fn search_by_content(&self, token: &str, keyword: &str) -> Vec<&MemoryData> {
        self.store.search_by_content(token, keyword)
    }

    /// 检查 Token 是否存在
    /// 
    /// # Arguments
    /// * `token` - 用户 Token
    /// 
    /// # Returns
    /// * `bool` - Token 是否存在
    pub fn token_exists(&self, token: &str) -> bool {
        self.store.token_exists(token)
    }

    /// 获取指定 Token 的记忆数量
    /// 
    /// # Arguments
    /// * `token` - 用户 Token
    /// 
    /// # Returns
    /// * `usize` - 记忆数量
    pub fn memory_count(&self, token: &str) -> usize {
        self.store.memory_count(token)
    }

    /// 获取数据文件路径
    pub fn data_path(&self) -> &Path {
        &self.data_path
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::TempDir;

    fn setup_test_db() -> (TempDir, MemoryDatabase) {
        let temp_dir = TempDir::new().unwrap();
        let db = MemoryDatabase::new(temp_dir.path()).unwrap();
        (temp_dir, db)
    }

    #[test]
    fn test_create_and_read_memory() {
        let (_temp_dir, mut db) = setup_test_db();
        let token = "test_token";

        // 创建记忆
        let memory_id = db.create_memory(token, "测试内容".to_string()).unwrap();

        // 读取记忆
        let memory = db.get_memory(token, &memory_id);
        assert!(memory.is_some());
        assert_eq!(memory.unwrap().memory_content, "测试内容");
    }

    #[test]
    fn test_update_memory() {
        let (_temp_dir, mut db) = setup_test_db();
        let token = "test_token";

        // 创建记忆
        let memory_id = db.create_memory(token, "原始内容".to_string()).unwrap();

        // 更新记忆
        let updated = db
            .update_memory_content(token, &memory_id, "更新后的内容".to_string())
            .unwrap();
        assert!(updated);

        // 验证更新
        let memory = db.get_memory(token, &memory_id).unwrap();
        assert_eq!(memory.memory_content, "更新后的内容");
    }

    #[test]
    fn test_delete_memory() {
        let (_temp_dir, mut db) = setup_test_db();
        let token = "test_token";

        // 创建记忆
        let memory_id = db.create_memory(token, "待删除内容".to_string()).unwrap();
        assert_eq!(db.memory_count(token), 1);

        // 删除记忆
        let removed = db.delete_memory(token, &memory_id).unwrap();
        assert!(removed.is_some());
        assert_eq!(db.memory_count(token), 0);
    }

    #[test]
    fn test_search_by_tag() {
        let (_temp_dir, mut db) = setup_test_db();
        let token = "test_token";

        // 创建带标签的记忆
        db.create_memory_with_tags(
            token,
            "工作记忆".to_string(),
            vec!["work".to_string()],
        )
        .unwrap();
        db.create_memory_with_tags(
            token,
            "日常记忆".to_string(),
            vec!["daily".to_string()],
        )
        .unwrap();

        // 搜索
        let work_memories = db.search_by_tag(token, "work");
        assert_eq!(work_memories.len(), 1);
        assert_eq!(work_memories[0].memory_content, "工作记忆");
    }

    #[test]
    fn test_persistence() {
        let temp_dir = TempDir::new().unwrap();
        let token = "test_token";
        let memory_id;

        // 创建数据库并添加记忆
        {
            let mut db = MemoryDatabase::new(temp_dir.path()).unwrap();
            memory_id = db.create_memory(token, "持久化测试".to_string()).unwrap();
        }

        // 重新加载数据库
        {
            let db = MemoryDatabase::new(temp_dir.path()).unwrap();
            let memory = db.get_memory(token, &memory_id);
            assert!(memory.is_some());
            assert_eq!(memory.unwrap().memory_content, "持久化测试");
        }
    }
}
