-- The previous worker used the same blocked flag for observation and session
-- limits. Retry old blocks once with the paged fallback. Scopes still over the
-- session limit will block again without changing the committed projection.
UPDATE mysmarthome.session_dirty
SET blocked = false,
    retry_at = clock_timestamp(),
    queued_at = clock_timestamp(),
    revision = nextval('mysmarthome.session_dirty_revision')
WHERE blocked;
