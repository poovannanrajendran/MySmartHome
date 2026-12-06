-- Supports bounded device/source history pages ordered by timestamp and stable ID.
CREATE INDEX observations_history_cursor
    ON mysmarthome.observations (device_id, source, observed_at, observation_id COLLATE "C");
