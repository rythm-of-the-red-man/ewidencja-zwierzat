import { computed, inject, nextTick, onBeforeUnmount, provide, reactive, ref, shallowRef, watch, type InjectionKey, type Ref, type WatchSource } from 'vue'

const activeWritersKey: InjectionKey<Set<symbol>> = Symbol('card writers')
export function reportCardSave(saving: WatchSource<boolean>) {
  const writers = inject(activeWritersKey, undefined)
  if (!writers) return
  const writer = Symbol()
  watch(saving, (active) => {
    if (active) writers.add(writer)
    else writers.delete(writer)
  }, { flush: 'sync', immediate: true })
  onBeforeUnmount(() => writers.delete(writer))
}


function values(form: HTMLFormElement) {
  return JSON.stringify(Array.from(form.elements).flatMap((field) => {
    if (field instanceof HTMLInputElement && ['radio', 'checkbox'].includes(field.type))
      return [[field.name, field.value, String(field.checked)]]
    if (field instanceof HTMLInputElement || field instanceof HTMLSelectElement || field instanceof HTMLTextAreaElement)
      return [[field.name, field.value]]
    return []
  }))
}

export function useCardEdits(article: Ref<HTMLElement | undefined>) {
  const writers = reactive(new Set<symbol>())
  provide(activeWritersKey, writers)
  const saving = computed(() => writers.size > 0)
  let baselines = new WeakMap<HTMLFormElement, string | undefined>()
  const pending = shallowRef<{ proceed: () => void; trigger?: HTMLElement | null }>()
  const revision = ref(0)

  function track(event: Event) {
    const form = event.target instanceof HTMLElement && event.target.closest('form')
    if (!form || baselines.has(form)) return
    // Focus and button clicks precede changes, including values filled by suggestions.
    const edited = event.type === 'input' || event.type === 'change'
    baselines.set(form, edited ? undefined : values(form))
  }

  function dirtyForm(editors?: string[]) {
    for (const form of article.value?.querySelectorAll('form') ?? []) {
      if (!baselines.has(form)) continue
      const editor = form.closest<HTMLElement>('[data-card-editor]')?.dataset.cardEditor
      if ((!editors || (editor && editors.includes(editor))) && values(form) !== baselines.get(form))
        return form
    }
  }

  function confirmDiscard(trigger: HTMLElement | null | undefined, proceed: () => void) {
    pending.value = { proceed, trigger }
  }

  function requestLeave(trigger: HTMLElement | null | undefined, proceed: () => void) {
    if (saving.value) return
    if (!dirtyForm()) {
      proceed()
      return
    }
    confirmDiscard(trigger, () => {
      baselines = new WeakMap()
      revision.value++
      proceed()
    })
  }

  function keepEditing() {
    const trigger = pending.value?.trigger
    pending.value = undefined
    void nextTick(() => trigger?.focus())
  }
  function discard() {
    const action = pending.value?.proceed
    pending.value = undefined
    action?.()
  }
  return { saving, track, dirtyForm, confirmDiscard, requestLeave, revision, pending, keepEditing, discard }
}
