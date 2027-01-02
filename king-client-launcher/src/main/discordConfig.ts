export function discordApplicationId(value = process.env.KINGCLIENT_DISCORD_APP_ID): string | null {
  return value?.trim() || null;
}
