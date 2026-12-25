import { ListCollection } from "../../../../_spark/common/zag/collection/list-collection.ts";
import { type CollectionItem } from "../../../../_spark/common/zag/collection/types.ts";
import { type CollectionOptions } from "../../../../_spark/common/zag/collection/types.ts";

export const collection = <T extends CollectionItem>(options: CollectionOptions<T>): ListCollection<T> => {
  return new ListCollection<T>(options)
}

collection.empty = (): ListCollection<CollectionItem> => {
  return new ListCollection<CollectionItem>({ items: [] })
}
