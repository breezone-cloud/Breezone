-- What a day of energy_days was computed from (a hash of the measures, the prices, the version of
-- Breezone): while it is the same, the day is read as kept instead of computed again. NULL: to be
-- computed again, as long as its detail is there.
ALTER TABLE energy_days ADD COLUMN basis TEXT;
