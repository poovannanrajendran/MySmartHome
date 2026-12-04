# Acceptance matrix

| Stage | Required scenarios |
|---|---|
| Simulator | Wait, 10 A to 6 A without fragmentation, correct units and energy, power loss, persisted replay, concurrent advances and malformed state rejection |
| Durable ingestion | Pause and resume, completion, reconnect, duplicate events, counter epochs, negative and malformed readings, partial data, missing intervals, restart, database outage and replay, graceful shutdown |
| Tariff/analytics | 7.2 kWh × 7p = £0.504; midnight, tariff boundaries, effective dates, both DST transitions, repeated local times, charging losses and configured efficiency |
| Hardware contract | Timeout, incorrect key, unsupported protocol, IP change, malformed payload, stable identity and field-by-field display comparison |
| Security | No exposed credentials, unauthenticated API rejected, default-deny capability checks, EV writes prohibited, invalid config rejected, simulator data isolated |
