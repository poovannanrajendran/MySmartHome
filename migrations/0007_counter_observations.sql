ALTER TABLE mysmarthome.observations
    ADD COLUMN counter_mwh bigint CHECK (counter_mwh >= 0),
    ADD COLUMN reset_verified boolean NOT NULL DEFAULT false;

ALTER TABLE mysmarthome.observations
    ADD CONSTRAINT observations_verified_reset_requires_counter
    CHECK (NOT reset_verified OR counter_mwh IS NOT NULL);
