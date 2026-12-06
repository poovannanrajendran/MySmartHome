-- Retry only blocked scopes whose versioned checkpoint proves ordered append.
-- Late and legacy work remains blocked until explicitly repaired or retried.
UPDATE mysmarthome.session_dirty d
SET blocked=false, retry_at=clock_timestamp(), queued_at=clock_timestamp(),
    revision=nextval('mysmarthome.session_dirty_revision')
FROM mysmarthome.session_checkpoint c
JOIN mysmarthome.session_refresh r USING (device_id,source)
WHERE d.device_id=c.device_id AND d.source=c.source AND d.blocked
  AND c.state_version=1 AND c.state_generation=r.generation
  AND (c.last_at,c.last_id COLLATE "C") < (d.earliest_at,d.earliest_id COLLATE "C");
