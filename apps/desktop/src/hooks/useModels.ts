import { useQuery, useMutation, useQueryClient } from "@tanstack/react-query";
import {
  listModels,
  createModel,
  updateModel,
  deleteModel,
} from "../invoke";
import { queryKeys } from "./queryKeys";
import type { Model } from "../invoke";

/**
 * Fetch models.
 *
 * When `providerId` is provided, the query key includes the provider so the
 * cache is segmented. Filtering is done client-side against the full model list.
 * When `availableOnly` is true, only models with channel bindings are returned.
 */
export function useModels(providerId?: string, availableOnly = false) {
  return useQuery<Model[]>({
    queryKey: providerId
      ? queryKeys.models.byProvider(providerId)
      : queryKeys.models.lists(),
    queryFn: () =>
      listModels(providerId, availableOnly).then((v) => {
        const arr = Array.isArray(v) ? v : [];
        return providerId
          ? arr.filter((m) => m.providerId === providerId)
          : arr;
      }),
  });
}

/** Mutation to create a new model. Invalidates model queries on success. */
export function useCreateModel() {
  const qc = useQueryClient();
  return useMutation({
    mutationFn: (args: {
      clientName: string;
      providerId: string;
      priceInput: number;
      priceOutput: number;
      contextWindow: number;
    }) => createModel(args),
    onSuccess: () => {
      void qc.invalidateQueries({ queryKey: queryKeys.models.all });
    },
  });
}

/** Mutation to update an existing model. Invalidates model queries on success. */
export function useUpdateModel() {
  const qc = useQueryClient();
  return useMutation({
    mutationFn: ({
      id,
      ...args
    }: {
      id: string;
      clientName?: string;
      priceInput?: number;
      priceOutput?: number;
      currency?: string;
      contextWindow?: number;
    }) => updateModel(id, args),
    onSuccess: () => {
      void qc.invalidateQueries({ queryKey: queryKeys.models.all });
    },
  });
}

/** Mutation to delete a model. Invalidates model and channel caches on success. */
export function useDeleteModel() {
  const qc = useQueryClient();
  return useMutation({
    mutationFn: (id: string) => deleteModel(id),
    onSuccess: () => {
      void qc.invalidateQueries({ queryKey: queryKeys.models.all });
      void qc.invalidateQueries({ queryKey: queryKeys.channels.all });
    },
  });
}
