//! Reads a streamed answer line by line.

use futures_util::StreamExt;
use serde_json::Value;

use crate::ModelError;

/// One line this long means something is wrong, not a real answer.
const MAX_LINE: usize = 4_000_000;

/// Calls `each` for every `data:` line that holds JSON.
pub(crate) async fn read(
    reply: reqwest::Response,
    mut each: impl FnMut(Value) -> Result<(), ModelError> + Send,
) -> Result<(), ModelError> {
    let mut stream = reply.bytes_stream();
    let mut held: Vec<u8> = Vec::new();
    while let Some(part) = stream.next().await {
        // Bytes are joined before they become text, so a letter split between
        // two parts is never damaged.
        for piece in part.map_err(|_| ModelError::Broken)?.split_inclusive(|b| *b == b'\n') {
            held.extend_from_slice(piece);
            if held.len() > MAX_LINE {
                return Err(ModelError::Broken);
            }
            if held.last() == Some(&b'\n') {
                line(&held, &mut each)?;
                held.clear();
            }
        }
    }
    line(&held, &mut each)
}

fn line(bytes: &[u8], each: &mut (impl FnMut(Value) -> Result<(), ModelError> + Send)) -> Result<(), ModelError> {
    let text = std::str::from_utf8(bytes).map_err(|_| ModelError::Broken)?.trim();
    match text.strip_prefix("data:").map(str::trim) {
        None | Some("" | "[DONE]") => Ok(()),
        Some(json) => each(serde_json::from_str(json).map_err(|_| ModelError::Broken)?),
    }
}
