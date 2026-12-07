-- Completion is an observation bound, not an exact charging end time.
ALTER TABLE mysmarthome.observations DROP CONSTRAINT observations_state_check;
ALTER TABLE mysmarthome.observations ADD CONSTRAINT observations_state_check CHECK (state IN ('waiting', 'charging', 'offline', 'completed'));
ALTER TABLE mysmarthome.observations ADD CONSTRAINT observations_completed_power_check CHECK (state <> 'completed' OR power_w IS NOT DISTINCT FROM 0);
ALTER TABLE mysmarthome.session_projection DROP CONSTRAINT session_projection_state_check;
ALTER TABLE mysmarthome.session_projection ADD CONSTRAINT session_projection_state_check CHECK (state IN ('charging', 'waiting', 'interrupted', 'completed'));
ALTER TABLE mysmarthome.session_projection ADD COLUMN completion_at timestamptz CHECK (isfinite(completion_at));
