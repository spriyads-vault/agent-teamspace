//! Errors as people see them. Details go to the log, never to the screen.

use axum::{
    Json,
    http::StatusCode,
    response::{IntoResponse, Response},
};
use serde::Serialize;
use ts_rs::TS;

#[derive(Debug, Serialize, TS)]
#[ts(export)]
pub struct Problem {
    pub message: String,
}

#[derive(Debug)]
pub struct ApiError(pub StatusCode, pub String);

pub type Answer<T> = Result<Json<T>, ApiError>;

impl ApiError {
    pub fn bad(message: impl Into<String>) -> Self {
        Self(StatusCode::UNPROCESSABLE_ENTITY, message.into())
    }
    #[must_use]
    pub fn sign_in() -> Self {
        Self(StatusCode::UNAUTHORIZED, "Please log in.".into())
    }
    #[must_use]
    pub fn not_found() -> Self {
        Self(StatusCode::NOT_FOUND, "This does not exist, or you cannot see it.".into())
    }
    #[must_use]
    pub fn owners_only() -> Self {
        Self(StatusCode::FORBIDDEN, "Only an owner can do this.".into())
    }
    #[must_use]
    pub fn slow_down() -> Self {
        Self(StatusCode::TOO_MANY_REQUESTS, "That was too many tries. Please wait a few minutes.".into())
    }
    pub fn inside(what: &str, e: impl std::fmt::Display) -> Self {
        tracing::error!(error = %e, "{what}");
        Self(StatusCode::INTERNAL_SERVER_ERROR, "Something went wrong on our side. Please try again.".into())
    }
}

impl From<teamspace_store::Error> for ApiError {
    fn from(e: teamspace_store::Error) -> Self {
        use teamspace_store::Error as E;
        match e {
            E::NotFound => Self::not_found(),
            E::Conflict => Self(StatusCode::CONFLICT, "Someone changed this first. Please look at it again.".into()),
            E::Refused(why) => Self::bad(why),
            E::Database(e) => Self::inside("database", e),
        }
    }
}

impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        (self.0, Json(Problem { message: self.1 })).into_response()
    }
}
