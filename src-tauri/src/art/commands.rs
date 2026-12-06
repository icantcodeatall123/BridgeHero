//! Art Studio commands (port of ArtStudioHandler.ipc.ts). Inputs/outputs match src-shared/interfaces/ipc.interface.ts.

use std::sync::Arc;

use serde::Deserialize;
use tauri::{AppHandle, Emitter, State};

use super::{
	AlbumArtResult, ArtCtx, ArtDownloadOptions, BackgroundGenerateOptions, BatchResult, ChartArtMatch, ChartAssets, DeleteCounts,
	ImageKind, OpResult, PROGRESS_EVENT,
};
use crate::error::CmdResult;
use crate::AppState;

fn ctx<'a>(app: &AppHandle, state: &'a AppState) -> ArtCtx<'a> {
	let app = app.clone();
	ArtCtx {
		db: &state.db,
		http: &state.http,
		progress: Arc::new(move |progress| {
			let _ = app.emit(PROGRESS_EVENT, progress);
		}),
	}
}

#[derive(Debug, Deserialize)]
pub struct SearchInput {
	#[serde(default)]
	artist: String,
	#[serde(default)]
	album: String,
}

/// `{ chartPath, maxSize? }`. `maxSize` is accepted and ignored, as in the TS (the whole image is returned).
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DataUrlInput {
	chart_path: String,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BatchRegenerateInput {
	chart_ids: Vec<i64>,
	#[serde(default, deserialize_with = "super::lenient_number")]
	blur_amount: Option<f64>,
}

#[tauri::command]
pub async fn art_search_album_art(state: State<'_, AppState>, input: SearchInput) -> CmdResult<Vec<AlbumArtResult>> {
	Ok(super::itunes::search_album_art(&state.http, &input.artist, &input.album).await)
}

#[tauri::command]
pub async fn art_download_image(app: AppHandle, state: State<'_, AppState>, input: ArtDownloadOptions) -> CmdResult<String> {
	Ok(super::download_image_for_chart(&ctx(&app, &state), input).await?)
}

#[tauri::command]
pub async fn art_generate_background(app: AppHandle, state: State<'_, AppState>, input: BackgroundGenerateOptions) -> CmdResult<String> {
	Ok(super::generate_background_for_chart(&ctx(&app, &state), input).await?)
}

#[tauri::command]
pub async fn art_get_charts_missing_album_art(state: State<'_, AppState>, input: Option<i64>) -> CmdResult<Vec<ChartArtMatch>> {
	Ok(super::charts_missing(&state.db, ImageKind::Album, input)?)
}

#[tauri::command]
pub async fn art_get_charts_missing_background(state: State<'_, AppState>, input: Option<i64>) -> CmdResult<Vec<ChartArtMatch>> {
	Ok(super::charts_missing(&state.db, ImageKind::Background, input)?)
}

#[tauri::command]
pub async fn art_check_chart_assets(state: State<'_, AppState>, input: i64) -> CmdResult<ChartAssets> {
	Ok(super::check_chart_assets(&state.db, input).await?)
}

#[tauri::command]
pub async fn art_batch_fetch_album_art(app: AppHandle, state: State<'_, AppState>, input: Vec<i64>) -> CmdResult<BatchResult> {
	Ok(super::batch_fetch_album_art(&ctx(&app, &state), &input).await)
}

#[tauri::command]
pub async fn art_batch_generate_backgrounds(app: AppHandle, state: State<'_, AppState>, input: Vec<i64>) -> CmdResult<BatchResult> {
	Ok(super::batch_generate_backgrounds(&ctx(&app, &state), &input).await)
}

#[tauri::command]
pub async fn art_delete_background(state: State<'_, AppState>, input: i64) -> CmdResult<OpResult> {
	Ok(super::delete_art(&state.db, input, ImageKind::Background).await)
}

#[tauri::command]
pub async fn art_delete_album_art(state: State<'_, AppState>, input: i64) -> CmdResult<OpResult> {
	Ok(super::delete_art(&state.db, input, ImageKind::Album).await)
}

#[tauri::command]
pub async fn art_get_album_art_data_url(input: DataUrlInput) -> CmdResult<Option<String>> {
	Ok(super::image_data_url(input.chart_path, ImageKind::Album).await)
}

#[tauri::command]
pub async fn art_get_background_data_url(input: DataUrlInput) -> CmdResult<Option<String>> {
	Ok(super::image_data_url(input.chart_path, ImageKind::Background).await)
}

#[tauri::command]
pub async fn art_batch_delete_backgrounds(state: State<'_, AppState>, input: Vec<i64>) -> CmdResult<DeleteCounts> {
	Ok(super::batch_delete_backgrounds(&state.db, &input).await)
}

#[tauri::command]
pub async fn art_batch_regenerate_backgrounds(app: AppHandle, state: State<'_, AppState>, input: BatchRegenerateInput) -> CmdResult<BatchResult> {
	Ok(super::batch_regenerate_backgrounds(&ctx(&app, &state), &input.chart_ids, input.blur_amount).await)
}
