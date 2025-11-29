use anyhow::Result;
use memory_rmcp_2::MemoryDatabase;
use rmcp::{
    transport::streamable_http_server::{
        session::local::LocalSessionManager, StreamableHttpService,
    },
    ErrorData as McpError, RoleServer, ServerHandler,
    handler::server::{router::tool::ToolRouter, wrapper::Parameters},
    model::*,
    service::RequestContext,
    tool, tool_handler, tool_router,
};
use std::sync::Arc;
use tokio::sync::Mutex;
use tracing_subscriber::{layer::SubscriberExt, util::SubscriberInitExt};

const BIND_ADDRESS: &str = "127.0.0.1:8080";
const DATA_DIR: &str = "data";

/// Memory MCP 服务
/// 提供记忆的存储和检索功能
#[derive(Clone)]
pub struct MemoryMcpServer {
    db: Arc<Mutex<MemoryDatabase>>,
    tool_router: ToolRouter<MemoryMcpServer>,
}

/// 获取记忆的请求参数
#[derive(Debug, serde::Deserialize, schemars::JsonSchema)]
pub struct GetMemoriesArgs {
    /// 用户的 Token（从 URL 路径中提取）
    #[serde(skip)]
    pub token: String,
}

/// 创建记忆的请求参数
#[derive(Debug, serde::Deserialize, schemars::JsonSchema)]
pub struct CreateMemoryArgs {
    /// 记忆内容
    pub content: String,
    /// 可选的标签列表
    #[serde(default)]
    pub tags: Vec<String>,
}

#[tool_router]
impl MemoryMcpServer {
    pub fn new() -> Result<Self> {
        let db = MemoryDatabase::new(DATA_DIR)?;
        Ok(Self {
            db: Arc::new(Mutex::new(db)),
            tool_router: Self::tool_router(),
        })
    }

    /// 从请求上下文中提取 Token
    fn extract_token_from_context(&self, ctx: &RequestContext<RoleServer>) -> Option<String> {
        if let Some(http_request_part) = ctx.extensions.get::<axum::http::request::Parts>() {
            let uri = &http_request_part.uri;
            let path = uri.path();
            
            // 解析路径格式: /token_value/mcp
            // 路径去掉前导的 '/'
            let path_without_leading_slash = path.strip_prefix('/').unwrap_or(path);
            let parts: Vec<&str> = path_without_leading_slash.split('/').collect();
            
            // 第一部分就是 token
            if !parts.is_empty() && !parts[0].is_empty() {
                return Some(parts[0].to_string());
            }
        }
        None
    }

    /// 获取指定 Token 下的所有记忆
    #[tool(description = "获取当前用户的所有记忆")]
    async fn get_memories(
        &self,
        ctx: RequestContext<RoleServer>,
    ) -> Result<CallToolResult, McpError> {
        // 从上下文中提取 token
        let token = self.extract_token_from_context(&ctx).ok_or_else(|| {
            McpError::invalid_params("无法从 URL 中提取 Token", None)
        })?;

        let db = self.db.lock().await;
        
        // 获取所有记忆
        match db.get_all_memories(&token) {
            Some(memories) => {
                let json = serde_json::to_string_pretty(&memories)
                    .map_err(|e| McpError::internal_error(format!("序列化失败: {}", e), None))?;
                
                Ok(CallToolResult::success(vec![Content::text(format!(
                    "找到 {} 条记忆:\n{}",
                    memories.len(),
                    json
                ))]))
            }
            None => {
                Ok(CallToolResult::success(vec![Content::text(format!(
                    "Token '{}' 下暂无记忆",
                    token
                ))]))
            }
        }
    }

    /// 为指定 Token 创建新记忆
    #[tool(description = "创建新的记忆")]
    async fn create_memory(
        &self,
        Parameters(args): Parameters<CreateMemoryArgs>,
        ctx: RequestContext<RoleServer>,
    ) -> Result<CallToolResult, McpError> {
        // 从上下文中提取 token
        let token = self.extract_token_from_context(&ctx).ok_or_else(|| {
            McpError::invalid_params("无法从 URL 中提取 Token", None)
        })?;

        let mut db = self.db.lock().await;

        // 创建记忆
        let memory_id = if args.tags.is_empty() {
            db.create_memory(&token, args.content.clone())
        } else {
            db.create_memory_with_tags(&token, args.content.clone(), args.tags.clone())
        }
        .map_err(|e| McpError::internal_error(format!("创建记忆失败: {}", e), None))?;

        let response = serde_json::json!({
            "success": true,
            "message": "记忆创建成功",
            "token": token,
            "memory_id": memory_id,
            "content": args.content,
            "tags": args.tags,
        });

        Ok(CallToolResult::success(vec![Content::text(
            serde_json::to_string_pretty(&response).unwrap()
        )]))
    }
}

#[tool_handler]
impl ServerHandler for MemoryMcpServer {
    fn get_info(&self) -> ServerInfo {
        ServerInfo {
            protocol_version: ProtocolVersion::V_2024_11_05,
            capabilities: ServerCapabilities::builder()
                .enable_tools()
                .build(),
            server_info: Implementation {
                name: "memory-mcp-server".to_string(),
                version: env!("CARGO_PKG_VERSION").to_string(),
                title: None,
                icons: None,
                website_url: None,
            },
            instructions: Some(
                "Memory MCP 服务器提供记忆存储和检索功能。\n\n\
                 访问方式: http://localhost:8080/{token}/mcp\n\n\
                 可用工具:\n\
                 - get_memories: 获取当前 Token 下的所有记忆\n\
                 - create_memory: 创建新的记忆（参数: content, tags）\n\n\
                 注意: Token 无需预先创建，首次使用时会自动创建。"
                    .to_string(),
            ),
        }
    }

    async fn initialize(
        &self,
        _request: InitializeRequestParam,
        context: RequestContext<RoleServer>,
    ) -> Result<InitializeResult, McpError> {
        if let Some(http_request_part) = context.extensions.get::<axum::http::request::Parts>() {
            let initialize_headers = &http_request_part.headers;
            let initialize_uri = &http_request_part.uri;
            tracing::info!(
                ?initialize_headers,
                %initialize_uri,
                "Memory MCP Server initialized"
            );
        }
        Ok(self.get_info())
    }
}

#[tokio::main]
async fn main() -> Result<()> {
    // 初始化日志
    tracing_subscriber::registry()
        .with(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| "info".to_string().into()),
        )
        .with(tracing_subscriber::fmt::layer())
        .init();

    tracing::info!("启动 Memory MCP Server...");
    tracing::info!("数据存储目录: {}", DATA_DIR);

    // 创建路由器
    // 由于 axum 的限制，我们使用固定路径 /mcp，并从完整的请求路径中提取 token
    // 实际访问路径仍然是 /token_value/mcp
    let app = axum::Router::new()
        .route("/{*path}", axum::routing::any(|req: axum::extract::Request| async move {
            use axum::response::IntoResponse;
            
            let uri = req.uri().clone();
            let path = uri.path();
            
            // 检查路径是否以 /mcp 结尾
            if path.ends_with("/mcp") {
                // 创建service并处理请求
                let service = StreamableHttpService::new(
                    || MemoryMcpServer::new().map_err(|e| std::io::Error::new(std::io::ErrorKind::Other, e)),
                    LocalSessionManager::default().into(),
                    Default::default(),
                );
                
                match tower::ServiceExt::oneshot(service, req).await {
                    Ok(response) => response.into_response(),
                    Err(_) => (
                        axum::http::StatusCode::INTERNAL_SERVER_ERROR,
                        "Internal Server Error"
                    ).into_response(),
                }
            } else {
                (
                    axum::http::StatusCode::OK,
                    "Memory MCP Server is running.\nAccess format: http://localhost:8080/{token}/mcp\nExample: http://localhost:8080/user_token_123/mcp"
                ).into_response()
            }
        }));

    // 绑定监听
    let tcp_listener = tokio::net::TcpListener::bind(BIND_ADDRESS).await?;
    tracing::info!("服务监听地址: {}", BIND_ADDRESS);
    tracing::info!("访问格式: http://{}/{{token}}/mcp", BIND_ADDRESS);
    tracing::info!("示例: http://{}/user_token_123/mcp", BIND_ADDRESS);

    // 启动服务
    axum::serve(tcp_listener, app)
        .with_graceful_shutdown(async {
            tokio::signal::ctrl_c().await.unwrap();
            tracing::info!("收到关闭信号，正在优雅关闭...");
        })
        .await?;

    Ok(())
}
