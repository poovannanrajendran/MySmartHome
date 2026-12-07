-- Generic devices are deliberately separate from EV observations and their triggers.
CREATE TABLE mysmarthome.devices (
    device_id uuid PRIMARY KEY,
    source text NOT NULL CHECK (length(source) BETWEEN 1 AND 128),
    external_id text NOT NULL CHECK (length(external_id) BETWEEN 1 AND 256),
    name text NOT NULL CHECK (length(name) BETWEEN 1 AND 256),
    device_type text NOT NULL CHECK (device_type IN ('plug', 'sensor', 'ev_charger')),
    adapter text NOT NULL CHECK (length(adapter) BETWEEN 1 AND 128),
    UNIQUE (source, external_id),
    UNIQUE (device_id, source)
);

CREATE TABLE mysmarthome.device_metrics (
    device_id uuid NOT NULL REFERENCES mysmarthome.devices(device_id),
    metric_key text NOT NULL CHECK (length(metric_key) BETWEEN 1 AND 128),
    unit text NOT NULL CHECK (length(unit) BETWEEN 1 AND 64),
    kind text NOT NULL CHECK (kind IN ('gauge', 'counter')),
    PRIMARY KEY (device_id, metric_key),
    UNIQUE (device_id, metric_key, kind)
);

CREATE TABLE mysmarthome.metric_readings (
    device_id uuid NOT NULL,
    source text NOT NULL,
    reading_id text NOT NULL CHECK (length(reading_id) BETWEEN 1 AND 128),
    metric_key text NOT NULL,
    kind text NOT NULL,
    observed_at timestamptz NOT NULL CHECK (isfinite(observed_at)),
    value numeric(24, 6),
    quality text NOT NULL CHECK (quality IN ('measured', 'estimated', 'missing')),
    counter_epoch text CHECK (length(counter_epoch) BETWEEN 1 AND 128),
    PRIMARY KEY (device_id, source, metric_key, reading_id),
    FOREIGN KEY (device_id, source) REFERENCES mysmarthome.devices(device_id, source),
    FOREIGN KEY (device_id, metric_key, kind) REFERENCES mysmarthome.device_metrics(device_id, metric_key, kind),
    CHECK ((quality = 'missing') = (value IS NULL)),
    CHECK (value IS NULL OR value <> 'NaN'::numeric),
    CHECK (counter_epoch IS NULL OR kind = 'counter')
);
CREATE INDEX metric_readings_history ON mysmarthome.metric_readings
    (device_id, source, metric_key, observed_at, reading_id COLLATE "C");
