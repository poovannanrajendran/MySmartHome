-- NULL version marks legacy checkpoints whose active state is unknown.
ALTER TABLE mysmarthome.session_checkpoint
  ADD COLUMN state_version integer,
  ADD COLUMN state_generation bigint,
  ADD COLUMN active_id text,
  ADD COLUMN active_start timestamptz,
  ADD COLUMN active_state text,
  ADD COLUMN previous_us bigint,
  ADD COLUMN previous_power integer,
  ADD COLUMN active_us numeric(39,0),
  ADD COLUMN watt_us numeric(39,0),
  ADD COLUMN partial boolean,
  ADD COLUMN missing_power boolean,
  ADD COLUMN gap_exceeded boolean;
ALTER TABLE mysmarthome.session_checkpoint
ADD CONSTRAINT session_checkpoint_state_valid CHECK ((
    -- Legacy checkpoint: the running state has not yet been rebuilt.
    (state_version IS NULL AND state_generation IS NULL
     AND active_id IS NULL AND active_start IS NULL AND active_state IS NULL
     AND previous_us IS NULL AND previous_power IS NULL
     AND active_us IS NULL AND watt_us IS NULL AND partial IS NULL
     AND missing_power IS NULL AND gap_exceeded IS NULL)
    OR
    (state_version = 1 AND state_generation IS NOT NULL AND state_generation > 0
     AND (
         -- Known empty state, including a trailing offline observation.
         (active_id IS NULL AND active_start IS NULL AND active_state IS NULL
          AND previous_us IS NULL AND previous_power IS NULL
          AND active_us IS NULL AND watt_us IS NULL AND partial IS NULL
          AND missing_power IS NULL AND gap_exceeded IS NULL)
         OR
         -- An open session carries all exact totals and quality flags.
         (active_id IS NOT NULL AND active_start IS NOT NULL
          AND active_state IN ('charging', 'waiting')
          AND active_us IS NOT NULL AND active_us >= 0
          AND watt_us IS NOT NULL AND watt_us >= 0
          AND partial IS NOT NULL AND missing_power IS NOT NULL
          AND gap_exceeded IS NOT NULL
          AND (previous_power IS NULL OR (previous_us IS NOT NULL AND previous_power >= 0))
          AND ((active_state = 'waiting' AND previous_us IS NULL)
               OR (active_state = 'charging' AND previous_us IS NOT NULL)))
     ))
) IS TRUE);
