-- One coalesced work item per scope. Trigger and observation share a commit.
CREATE SEQUENCE mysmarthome.session_dirty_revision;
CREATE TABLE mysmarthome.session_dirty (
    device_id uuid NOT NULL,
    source text NOT NULL,
    revision bigint NOT NULL DEFAULT nextval('mysmarthome.session_dirty_revision'),
    change_count bigint NOT NULL DEFAULT 1,
    queued_at timestamptz NOT NULL DEFAULT clock_timestamp(),
    retry_at timestamptz NOT NULL DEFAULT clock_timestamp(),
    earliest_at timestamptz NOT NULL,
    earliest_id text COLLATE "C" NOT NULL,
    blocked boolean NOT NULL DEFAULT false,
    PRIMARY KEY (device_id, source)
);
CREATE TABLE mysmarthome.session_checkpoint (
    device_id uuid NOT NULL,
    source text NOT NULL,
    last_at timestamptz NOT NULL,
    last_id text COLLATE "C" NOT NULL,
    PRIMARY KEY (device_id, source)
);
ALTER TABLE mysmarthome.session_refresh DROP CONSTRAINT session_refresh_observation_count_check;
ALTER TABLE mysmarthome.session_refresh ADD CHECK (observation_count >= 0);
CREATE FUNCTION mysmarthome.mark_session_dirty() RETURNS trigger LANGUAGE plpgsql AS $$
BEGIN
    INSERT INTO mysmarthome.session_dirty(device_id,source,earliest_at,earliest_id)
    VALUES (NEW.device_id,NEW.source,NEW.observed_at,NEW.observation_id)
    ON CONFLICT(device_id,source) DO UPDATE SET
      revision=nextval('mysmarthome.session_dirty_revision'),
      change_count=mysmarthome.session_dirty.change_count+1,
      retry_at=clock_timestamp(),
      earliest_at=CASE WHEN (EXCLUDED.earliest_at,EXCLUDED.earliest_id COLLATE "C") < (mysmarthome.session_dirty.earliest_at,mysmarthome.session_dirty.earliest_id COLLATE "C") THEN EXCLUDED.earliest_at ELSE mysmarthome.session_dirty.earliest_at END,
      earliest_id=CASE WHEN (EXCLUDED.earliest_at,EXCLUDED.earliest_id COLLATE "C") < (mysmarthome.session_dirty.earliest_at,mysmarthome.session_dirty.earliest_id COLLATE "C") THEN EXCLUDED.earliest_id ELSE mysmarthome.session_dirty.earliest_id END,
      blocked=mysmarthome.session_dirty.blocked;
    RETURN NEW;
END $$;
CREATE TRIGGER observation_session_dirty AFTER INSERT ON mysmarthome.observations
FOR EACH ROW EXECUTE FUNCTION mysmarthome.mark_session_dirty();
-- Existing projections remain usable and are rebuilt on the first worker run.
INSERT INTO mysmarthome.session_dirty(device_id,source,earliest_at,earliest_id)
SELECT DISTINCT ON (device_id,source) device_id,source,observed_at,observation_id
FROM mysmarthome.observations ORDER BY device_id,source,observed_at,observation_id COLLATE "C";

CREATE INDEX observations_offline_boundary ON mysmarthome.observations (device_id, source, observed_at, observation_id COLLATE "C") WHERE state = 'offline';
