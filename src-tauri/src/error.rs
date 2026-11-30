use serde::ser::{Serialize, SerializeStruct, Serializer};
use std::fmt;

use crate::config::MAX_OUTPUT_BYTES;

#[derive(Debug)]
pub enum AppError {
    Busy,
    Cancelled,
    Empty,
    TooLarge,
    Clipboard(String),
    Internal(String),
}

impl AppError {
    pub fn code(&self) -> &'static str {
        match self {
            AppError::Busy => "busy",
            AppError::Cancelled => "cancelled",
            AppError::Empty => "empty",
            AppError::TooLarge => "too_large",
            AppError::Clipboard(_) => "clipboard",
            AppError::Internal(_) => "internal",
        }
    }
}

impl fmt::Display for AppError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            AppError::Busy => write!(f, "Operasi lain sedang berjalan"),
            AppError::Cancelled => write!(f, "Operasi dibatalkan"),
            AppError::Empty => write!(f, "Tidak ada file untuk disalin"),
            AppError::TooLarge => write!(
                f,
                "Hasil melebihi batas {} MB. Hapus sebagian file lalu coba lagi",
                MAX_OUTPUT_BYTES / (1024 * 1024)
            ),
            AppError::Clipboard(e) => write!(f, "Gagal menyalin ke clipboard: {e}"),
            AppError::Internal(e) => write!(f, "Kesalahan internal: {e}"),
        }
    }
}

impl std::error::Error for AppError {}

impl Serialize for AppError {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        let mut st = s.serialize_struct("AppError", 2)?;
        st.serialize_field("code", self.code())?;
        st.serialize_field("message", &self.to_string())?;
        st.end()
    }
}