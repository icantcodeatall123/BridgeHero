use serde::{Serialize, Serializer};

/// Error type returned from Tauri commands. Serialized to the frontend as a plain message string.
#[derive(Debug, thiserror::Error)]
pub enum AppError {
	#[error("{0}")]
	Message(String),
	#[error(transparent)]
	Io(#[from] std::io::Error),
	#[error(transparent)]
	Json(#[from] serde_json::Error),
	#[error(transparent)]
	Http(#[from] reqwest::Error),
	#[error(transparent)]
	Sql(#[from] rusqlite::Error),
	#[error(transparent)]
	Tauri(#[from] tauri::Error),
	#[error(transparent)]
	Other(#[from] anyhow::Error),
}

impl AppError {
	pub fn msg(message: impl Into<String>) -> Self {
		AppError::Message(message.into())
	}
}

impl Serialize for AppError {
	fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
		serializer.serialize_str(&format!("{self:#}"))
	}
}

pub type CmdResult<T> = Result<T, AppError>;
