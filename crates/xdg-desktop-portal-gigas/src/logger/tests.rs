use super::*;

#[test]
fn maps_every_log_level_to_matching_tracing_filter() {
    assert_eq!(to_level_filter(LogLevel::Error), LevelFilter::ERROR);
    assert_eq!(to_level_filter(LogLevel::Warn), LevelFilter::WARN);
    assert_eq!(to_level_filter(LogLevel::Info), LevelFilter::INFO);
    assert_eq!(to_level_filter(LogLevel::Debug), LevelFilter::DEBUG);
    assert_eq!(to_level_filter(LogLevel::Trace), LevelFilter::TRACE);
}
