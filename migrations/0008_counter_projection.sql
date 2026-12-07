-- Checkpoints without counter state must rebuild before they can resume.
ALTER TABLE mysmarthome.session_checkpoint
  ADD COLUMN counter_checkpoint text,
  ADD COLUMN measured_mwh numeric(39,0),
  ADD COLUMN measured_seen boolean,
  ADD COLUMN measured_partial boolean,
  ADD COLUMN measured_previous boolean;

ALTER TABLE mysmarthome.session_projection
  ADD COLUMN measured_wh numeric(39,3),
  ADD COLUMN measured_coverage text NOT NULL DEFAULT 'unknown'
    CHECK (measured_coverage IN ('unknown', 'partial', 'complete'));

-- Legacy histories without counter data have a known empty counter state. Keep
-- their ordered checkpoints usable, including uninterrupted histories >10k.
-- Any pre-existing counters require bounded replay to establish their epoch.
UPDATE mysmarthome.session_checkpoint c
SET counter_checkpoint = '{"last_time_us":null,"last_energy_mwh":null,"epoch":0,"unverified_drop_pending":false}',
    measured_mwh = CASE WHEN c.active_id IS NOT NULL THEN 0 ELSE NULL END,
    measured_seen = CASE WHEN c.active_id IS NOT NULL THEN false ELSE NULL END,
    measured_partial = CASE WHEN c.active_id IS NOT NULL THEN true ELSE NULL END,
    measured_previous = CASE WHEN c.active_id IS NOT NULL THEN false ELSE NULL END
WHERE NOT EXISTS (
    SELECT 1 FROM mysmarthome.observations o
    WHERE o.device_id = c.device_id AND o.source = c.source
      AND o.counter_mwh IS NOT NULL
);
