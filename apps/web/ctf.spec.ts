import { test, expect } from "@playwright/test";

test("CTF Arena practice catalog and interactive simulator", async ({ page }) => {
  await page.goto("/");
  await page.getByRole("button", { name: "Start Learning" }).click();
  await page.getByRole("navigation").getByText("CTF Arena").click();

  await expect(page.getByRole("button", { name: /Practice CTF \(120\)/ })).toBeVisible();
  await page.getByPlaceholder(/Search challenges/i).fill("CTF-002");
  await page.getByRole("button", { name: /The Forgotten Draft/i }).click();

  await expect(page.getByText(/VaultNotes Storage Explorer/i)).toBeVisible();
  await page.getByLabel(/Purge temporary drafts on logout/i).check();
  await page.getByRole("button", { name: /Close Session \(Logout\)/i }).click();
  await page.getByRole("button", { name: /Start Fresh Session & Verify/i }).click();

  await expect(page.getByText(/Practice simulation verified!/i)).toBeVisible();
});
