use axum::{
    Json,
    extract::{Path, State},
    response::IntoResponse,
};
use serde::Serialize;
use tracing::info;

use crate::app_state::AppState;
use crate::models::{CreateFolderRequest, MoveImagesRequest, RenameFolderRequest};
use crate::services::FolderService;
use crate::utils::AppError;

/// 通用API响应结构
#[derive(Debug, Serialize)]
pub struct ApiResponse<T> {
    pub success: bool,
    pub message: String,
    pub data: Option<T>,
}

impl<T> ApiResponse<T> {
    pub fn success(message: &str, data: Option<T>) -> Self {
        Self {
            success: true,
            message: message.to_string(),
            data,
        }
    }
}

/// 获取文件夹树
pub async fn get_folder_tree(
    State(app_state): State<AppState>,
) -> Result<impl IntoResponse, AppError> {
    let tree = FolderService::get_tree(app_state.db_pool()).await?;
    Ok(Json(ApiResponse::success("获取文件夹树成功", Some(tree))))
}

/// 获取全部文件夹（扁平列表）
pub async fn list_folders(
    State(app_state): State<AppState>,
) -> Result<impl IntoResponse, AppError> {
    let folders = FolderService::list_all(app_state.db_pool()).await?;
    Ok(Json(ApiResponse::success(
        "获取文件夹列表成功",
        Some(folders),
    )))
}

/// 创建文件夹
pub async fn create_folder(
    State(app_state): State<AppState>,
    Json(req): Json<CreateFolderRequest>,
) -> Result<impl IntoResponse, AppError> {
    info!("收到创建文件夹请求: {}", req.name);
    let folder = FolderService::create(app_state.db_pool(), req).await?;
    Ok(Json(ApiResponse::success("创建文件夹成功", Some(folder))))
}

/// 重命名文件夹
pub async fn rename_folder(
    State(app_state): State<AppState>,
    Path(id): Path<i32>,
    Json(req): Json<RenameFolderRequest>,
) -> Result<impl IntoResponse, AppError> {
    info!("收到重命名文件夹请求: id={}", id);
    let folder = FolderService::rename(app_state.db_pool(), id, req).await?;
    Ok(Json(ApiResponse::success("重命名成功", Some(folder))))
}

/// 删除文件夹（递归删除子文件夹）
pub async fn delete_folder(
    State(app_state): State<AppState>,
    Path(id): Path<i32>,
) -> Result<impl IntoResponse, AppError> {
    info!("收到删除文件夹请求: id={}", id);
    let result = FolderService::delete(app_state.db_pool(), id).await?;
    Ok(Json(ApiResponse::success("删除成功", Some(result))))
}

/// 移动图片到文件夹
pub async fn move_images(
    State(app_state): State<AppState>,
    Json(req): Json<MoveImagesRequest>,
) -> Result<impl IntoResponse, AppError> {
    let count = req.hashes.len();
    info!("收到移动图片请求: {} 张", count);

    let moved = FolderService::move_images(app_state.db_pool(), req).await?;
    Ok(Json(ApiResponse::success(
        &format!("已移动 {moved} 张图片"),
        Some(moved),
    )))
}
