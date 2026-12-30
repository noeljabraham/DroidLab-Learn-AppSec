# The Forgotten Draft

VaultNotes allows learners to compose sensitive notes and save temporary drafts. However, when a user logs out, synthetic temporary drafts remain readable in `cache/drafts/draft_tmp_01.txt`.

Configure the logout cleanup lifecycle so temporary drafts are purged and the session is closed, while keeping encrypted private notes intact for authorized re-login.
