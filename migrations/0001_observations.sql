CREATE SCHEMA mysmarthome;

CREATE TABLE mysmarthome.observations (
    device_id uuid NOT NULL,
    source text NOT NULL CHECK (source IN ('simulator', 'tuya_local')),
    observation_id text NOT NULL CHECK (length(observation_id) BETWEEN 1 AND 128),
    observed_at timestamptz NOT NULL CHECK (isfinite(observed_at)),
    received_at timestamptz NOT NULL DEFAULT now() CHECK (isfinite(received_at)),
    state text NOT NULL CHECK (state IN ('waiting', 'charging', 'offline')),
    power_w integer CHECK (power_w >= 0),
    PRIMARY KEY (device_id, source, observation_id),
    CHECK (state <> 'offline' OR power_w IS NULL)
);

CREATE INDEX observations_device_time
    ON mysmarthome.observations (device_id, source, observed_at);
