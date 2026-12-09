//! taman-be — Kanban & Gantt Project Management backend.
//!
//! MN1 Sprint 1 (Project Overview): Project CRUD + overview counter.
//! Route dideklarasikan di [`routes::build`].

pub mod config;
pub mod db;
pub mod dto;
pub mod error;
pub mod handlers;
pub mod middleware;
pub mod models;
pub mod repositories;
pub mod routes;
pub mod services;
pub mod state;
