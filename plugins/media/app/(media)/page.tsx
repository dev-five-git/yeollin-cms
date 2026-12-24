import { readMenu } from '@/lib/menu-file'
import { MediaLibrary } from '@/plugins/media/MediaLibrary'

export default async function MediaPage() {
  return <MediaLibrary menu={await readMenu()} />
}
