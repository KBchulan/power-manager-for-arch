use anyhow::Result;
use crossterm::event::{self, Event, KeyEvent};
use tokio::time::{Duration, timeout};

pub async fn handle_events() -> Result<Option<KeyEvent>> {
    // Set a timeout to avoid blocking indefinitely
    let timeout_duration = Duration::from_millis(50);

    match timeout(timeout_duration, async {
        // Check if events are available without blocking
        if event::poll(Duration::from_millis(0))? {
            match event::read()? {
                Event::Key(key) => return Ok(Some(key)),
                _ => return Ok(None),
            }
        } else {
            return Ok(None);
        }
    })
    .await
    {
        Ok(result) => result,
        Err(_) => Ok(None), // Timeout occurred
    }
}
