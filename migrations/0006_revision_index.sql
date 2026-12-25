-- Page through one entry per stream, then resolve its latest snapshot via the PK.
CREATE INDEX revision_streams ON core.revisions(operation_id,event_id,correction,stream_id)
    WHERE version=1;
