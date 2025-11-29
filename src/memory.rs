use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use uuid::Uuid;

/// 单条记忆数据
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MemoryData {
    /// 记忆唯一标识
    pub memory_id: Uuid,
    /// 记忆内容
    pub memory_content: String,
    /// 记忆创建时间
    pub memory_created_at: DateTime<Utc>,
    /// 记忆更新时间
    pub memory_updated_at: DateTime<Utc>,
    /// 记忆标签（可选，用于分类检索）
    #[serde(default)]
    pub memory_tags: Vec<String>,
    /// 记忆元数据（可选，用于存储额外信息）
    #[serde(default)]
    pub memory_metadata: HashMap<String, String>,
}

impl MemoryData {
    /// 创建新的记忆数据
    pub fn new(content: String) -> Self {
        let now = Utc::now();
        Self {
            memory_id: Uuid::new_v4(),
            memory_content: content,
            memory_created_at: now,
            memory_updated_at: now,
            memory_tags: Vec::new(),
            memory_metadata: HashMap::new(),
        }
    }

    /// 创建带标签的记忆数据
    pub fn with_tags(content: String, tags: Vec<String>) -> Self {
        let mut memory = Self::new(content);
        memory.memory_tags = tags;
        memory
    }

    /// 更新记忆内容
    pub fn update_content(&mut self, content: String) {
        self.memory_content = content;
        self.memory_updated_at = Utc::now();
    }

    /// 添加标签
    pub fn add_tag(&mut self, tag: String) {
        if !self.memory_tags.contains(&tag) {
            self.memory_tags.push(tag);
            self.memory_updated_at = Utc::now();
        }
    }

    /// 添加元数据
    pub fn add_metadata(&mut self, key: String, value: String) {
        self.memory_metadata.insert(key, value);
        self.memory_updated_at = Utc::now();
    }
}

/// Token 对应的记忆存储
/// JSON 结构: { "token_value": [MemoryData1, MemoryData2, ...] }
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct MemoryStore {
    /// Token 到记忆列表的映射
    #[serde(flatten)]
    pub memories: HashMap<String, Vec<MemoryData>>,
}

impl MemoryStore {
    /// 创建空的记忆存储
    pub fn new() -> Self {
        Self {
            memories: HashMap::new(),
        }
    }

    /// 为指定 token 添加记忆
    pub fn add_memory(&mut self, token: &str, memory: MemoryData) {
        self.memories
            .entry(token.to_string())
            .or_insert_with(Vec::new)
            .push(memory);
    }

    /// 获取指定 token 的所有记忆
    pub fn get_memories(&self, token: &str) -> Option<&Vec<MemoryData>> {
        self.memories.get(token)
    }

    /// 获取指定 token 的所有记忆（可变引用）
    pub fn get_memories_mut(&mut self, token: &str) -> Option<&mut Vec<MemoryData>> {
        self.memories.get_mut(token)
    }

    /// 根据 token 和 memory_id 获取单条记忆
    pub fn get_memory(&self, token: &str, memory_id: &Uuid) -> Option<&MemoryData> {
        self.memories
            .get(token)?
            .iter()
            .find(|m| &m.memory_id == memory_id)
    }

    /// 根据 token 和 memory_id 获取单条记忆（可变引用）
    pub fn get_memory_mut(&mut self, token: &str, memory_id: &Uuid) -> Option<&mut MemoryData> {
        self.memories
            .get_mut(token)?
            .iter_mut()
            .find(|m| &m.memory_id == memory_id)
    }

    /// 删除指定 token 的某条记忆
    pub fn remove_memory(&mut self, token: &str, memory_id: &Uuid) -> Option<MemoryData> {
        if let Some(memories) = self.memories.get_mut(token) {
            if let Some(pos) = memories.iter().position(|m| &m.memory_id == memory_id) {
                return Some(memories.remove(pos));
            }
        }
        None
    }

    /// 删除指定 token 的所有记忆
    pub fn clear_memories(&mut self, token: &str) -> Option<Vec<MemoryData>> {
        self.memories.remove(token)
    }

    /// 检查 token 是否存在
    pub fn token_exists(&self, token: &str) -> bool {
        self.memories.contains_key(token)
    }

    /// 获取指定 token 的记忆数量
    pub fn memory_count(&self, token: &str) -> usize {
        self.memories.get(token).map(|v| v.len()).unwrap_or(0)
    }

    /// 按标签搜索指定 token 的记忆
    pub fn search_by_tag(&self, token: &str, tag: &str) -> Vec<&MemoryData> {
        self.memories
            .get(token)
            .map(|memories| {
                memories
                    .iter()
                    .filter(|m| m.memory_tags.contains(&tag.to_string()))
                    .collect()
            })
            .unwrap_or_default()
    }

    /// 按内容关键词搜索指定 token 的记忆
    pub fn search_by_content(&self, token: &str, keyword: &str) -> Vec<&MemoryData> {
        self.memories
            .get(token)
            .map(|memories| {
                memories
                    .iter()
                    .filter(|m| m.memory_content.contains(keyword))
                    .collect()
            })
            .unwrap_or_default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_memory_data_creation() {
        let memory = MemoryData::new("测试记忆内容".to_string());
        assert!(!memory.memory_id.is_nil());
        assert_eq!(memory.memory_content, "测试记忆内容");
        assert!(memory.memory_tags.is_empty());
    }

    #[test]
    fn test_memory_store_operations() {
        let mut store = MemoryStore::new();
        let token = "test_token_123";

        // 添加记忆
        let memory = MemoryData::new("第一条记忆".to_string());
        let memory_id = memory.memory_id;
        store.add_memory(token, memory);

        // 验证添加
        assert!(store.token_exists(token));
        assert_eq!(store.memory_count(token), 1);

        // 获取记忆
        let retrieved = store.get_memory(token, &memory_id);
        assert!(retrieved.is_some());
        assert_eq!(retrieved.unwrap().memory_content, "第一条记忆");

        // 删除记忆
        let removed = store.remove_memory(token, &memory_id);
        assert!(removed.is_some());
        assert_eq!(store.memory_count(token), 0);
    }

    #[test]
    fn test_json_serialization() {
        let mut store = MemoryStore::new();
        let token = "user_token_abc";

        store.add_memory(token, MemoryData::new("记忆1".to_string()));
        store.add_memory(token, MemoryData::new("记忆2".to_string()));

        // 序列化
        let json = serde_json::to_string_pretty(&store).unwrap();
        println!("JSON 输出:\n{}", json);

        // 反序列化
        let deserialized: MemoryStore = serde_json::from_str(&json).unwrap();
        assert_eq!(deserialized.memory_count(token), 2);
    }
}
