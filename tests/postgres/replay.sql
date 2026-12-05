\set ON_ERROR_STOP on
BEGIN;
\ir ../../migrations/0001_observations.sql

INSERT INTO mysmarthome.observations
    (device_id, source, observation_id, observed_at, state, power_w)
VALUES
    ('00000000-0000-0000-0000-000000000001', 'simulator', 'start', '2026-01-01T00:00:00Z', 'charging', 2400),
    ('00000000-0000-0000-0000-000000000001', 'simulator', 'end', '2026-01-01T01:00:00Z', 'offline', NULL);

INSERT INTO mysmarthome.observations
    (device_id, source, observation_id, observed_at, state, power_w)
VALUES
    ('00000000-0000-0000-0000-000000000001', 'simulator', 'start', '2026-01-01T00:00:00Z', 'charging', 2400)
ON CONFLICT (device_id, source, observation_id) DO NOTHING;

DO $test$
BEGIN
    IF (SELECT count(*) FROM mysmarthome.observations) <> 2 THEN
        RAISE EXCEPTION 'Replay inserted a duplicate observation';
    END IF;
    BEGIN
        INSERT INTO mysmarthome.observations
            (device_id, source, observation_id, observed_at, state, power_w)
        VALUES
            ('00000000-0000-0000-0000-000000000001', 'simulator', 'invalid', now(), 'offline', 0);
        RAISE EXCEPTION 'Offline reading accepted fabricated power';
    EXCEPTION WHEN check_violation THEN
        NULL;
    END;
END
$test$;
ROLLBACK;
