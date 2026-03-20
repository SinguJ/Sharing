/**
 * Sharing 共享页：基于 Aura 的语义色微调
 *
 * 目标：在浅色卡片（surface-100）与渐变背景上，保证正文 / 弱化文案 / 占位符
 * 与背景的对比度足够；深色模式下略提亮 muted 文案，避免「深底深字」。
 */
import { definePreset } from '@primeuix/themes'
import Aura from '@primevue/themes/aura'

export const SharingAura = definePreset(Aura, {
  semantic: {
    colorScheme: {
      light: {
        // 表单与输入内文字：略深于默认 surface.700，避免在浅灰底上发虚
        formField: {
          color: '{slate.800}',
          placeholderColor: '{slate.500}',
          iconColor: '{slate.500}',
        },
        // 全局 text token：面包屑、列表等组件会引用
        text: {
          color: '{slate.800}',
          hoverColor: '{slate.900}',
          mutedColor: '{slate.600}',
          hoverMutedColor: '{slate.700}',
        },
        // 主色略加深，保证白字对比与链接可读性
        primary: {
          color: '{primary.600}',
          contrastColor: '#ffffff',
          hoverColor: '{primary.700}',
          activeColor: '{primary.800}',
        },
      },
      dark: {
        formField: {
          // 深色表面上的输入文字：保持浅灰白，占位符略亮于默认
          color: '{zinc.100}',
          placeholderColor: '{zinc.400}',
          iconColor: '{zinc.400}',
        },
        text: {
          color: '{zinc.50}',
          hoverColor: '#ffffff',
          mutedColor: '{zinc.300}',
          hoverMutedColor: '{zinc.200}',
        },
      },
    },
  },
})
