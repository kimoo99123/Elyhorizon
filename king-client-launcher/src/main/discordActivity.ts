import { translate, type Lang } from '../shared/i18n';

export function buildDiscordActivity(
  playing: boolean,
  name: string | null,
  startedAt: number,
  language: Lang,
  imageKey = 'kingclient',
): Record<string, unknown> {
  return {
    details: translate(language, playing ? 'discord.presence.details' : 'discord.presence.launcher'),
    state: name
      ? translate(language, 'discord.presence.player', { name })
      : translate(language, 'discord.presence.state'),
    assets: {
      large_image: imageKey,
      large_text: translate(language, 'discord.presence.state'),
    },
    ...(playing ? { timestamps: { start: startedAt } } : {}),
    instance: false,
  };
}
