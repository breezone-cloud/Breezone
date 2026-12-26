-- The key of the server a node is, known from its invitation: every request sent to it is signed for
-- that key, so that it cannot be passed on to another server. The nodes added before have none:
-- they must be shared again.
ALTER TABLE nodes ADD COLUMN public_key TEXT;
