import type { TDocumentDefinitions } from 'pdfmake/interfaces'

async function loadRenderer() {
  const [{ default: pdfMake }, { default: fonts }] = await Promise.all([
    import('pdfmake/build/pdfmake'),
    import('pdfmake/build/vfs_fonts'),
  ])
  pdfMake.addVirtualFileSystem(fonts)
  return pdfMake
}

let renderer: ReturnType<typeof loadRenderer> | undefined

export async function renderPdf(definition: TDocumentDefinitions): Promise<string> {
  renderer ??= loadRenderer().catch((error: unknown) => {
    renderer = undefined
    throw error
  })
  return (await renderer).createPdf(definition).getBase64()
}
