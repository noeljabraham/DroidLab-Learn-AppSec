# Session Expired

The fictional CampusConnect student portal currently trusts cached session tokens even after their `expiresAt` timestamp has passed, and fails to clear the token store on logout.

Configure and validate the session lifecycle so expired tokens trigger reauthentication and logout performs complete token cleanup.
