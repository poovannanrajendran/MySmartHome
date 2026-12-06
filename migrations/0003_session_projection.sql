-- Projection rows are derived from immutable observations by an explicit refresh.
CREATE TABLE mysmarthome.session_refresh (
    device_id uuid NOT NULL,
    source text NOT NULL CHECK (source IN ('simulator', 'tuya_local')),
    generation bigint NOT NULL CHECK (generation > 0),
    observation_count bigint NOT NULL CHECK (observation_count BETWEEN 0 AND 10000),
    refreshed_at timestamptz NOT NULL DEFAULT clock_timestamp() CHECK (isfinite(refreshed_at)),
    PRIMARY KEY (device_id, source)
);

CREATE TABLE mysmarthome.session_projection (
    device_id uuid NOT NULL,
    source text NOT NULL,
    id text COLLATE "C" NOT NULL CHECK (length(id) BETWEEN 1 AND 128),
    start_at timestamptz NOT NULL CHECK (isfinite(start_at)),
    state text NOT NULL CHECK (state IN ('charging', 'waiting', 'interrupted')),
    estimated_wh numeric(30,6) CHECK (estimated_wh >= 0),
    covered_seconds numeric(30,6) NOT NULL CHECK (covered_seconds >= 0),
    completeness text NOT NULL CHECK (completeness IN ('complete', 'partial')),
    missing_power boolean NOT NULL,
    gap_exceeded boolean NOT NULL,
    offline_at timestamptz CHECK (isfinite(offline_at)),
    PRIMARY KEY (device_id, source, id),
    FOREIGN KEY (device_id, source)
        REFERENCES mysmarthome.session_refresh(device_id, source) ON DELETE CASCADE
);

CREATE INDEX session_projection_cursor
    ON mysmarthome.session_projection (device_id, source, start_at, id COLLATE "C");
