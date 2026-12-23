> English version · [German source](../../../betrieb/admin/README.md)

# Internal passkey test · 20.12.2026

Co-author: OpenAI Codex

The user interface runs separately at https://admin.shoplab.ppc.at:19443/ and stays apart from the public shop. Only index.html, sprachen.js, admin.js and the product template are handed to Seda. SeDat removes the prefix /api before forwarding to the local Rust API.

For the test, migrate an empty temporary database, create the first account there with ppc-admin bootstrap probe Testkonto, and make only this test instance available with RP ID admin.example.test and origin https://admin.example.test through an SSH tunnel at 127.0.0.1:19865. Pass the enrolment code only through the process variable SHOPLAB_PROBE. With Edge installed and playwright-core in the Node search path, run node betrieb/admin/test.cjs. Afterwards stop the tunnel and the test instance and remove the disposable database.

The test provides the browser origin through Playwright. A virtual CTAP2 key registers and signs in to the test account. The real API verifies the sign-in. The test reads the account level and signs out. Browser storage stays empty. The test proves neither real hardware nor the protection of a production admin origin. Real hardware must be checked during personal enrolment.

## Product drafts

The user interface also needs /artikel-v1.csv from docs/vorlagen and the two authenticated endpoints GET /v1/artikel and POST /v1/artikel/entwurf. The list shows up to 100 current products including gross cents, physical stock without deducting reservations, and the number of images. No upload and no change to prices or stock. The CSV preview processes exactly one row, in pieces and with a whole-number tax rate. The source number is displayed but not yet permanently assigned. It is therefore not approved for bulk imports. The internal number and existing master data must be given separately. The sample number A001 stays blocked. Saving as a draft requires level 2 and a reason. The business event, the admin action and the creation run in the same transaction.

Before the browser test, create the following test master data, only in the empty disposable database.

```sql
INSERT INTO katalog.hersteller (id,name,land) VALUES ('probe','Probe','AT');
INSERT INTO katalog.artikelgruppe (id,name,aufschlag_bp,mindestaufschlag_bp)
VALUES ('kabel','Kabel',2000,500);
```

The browser test also covers the preview without writing, the rejection of the sample number and of several rows, rollback when the reason is missing, single creation, duplicates and the end of the session. The CSV file is served separately on the internal host.
