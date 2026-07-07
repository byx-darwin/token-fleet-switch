import { useQuery, useMutation, useQueryClient } from "@tanstack/react-query";
import {
  listProviders,
  createProvider,
  updateProvider,
  deleteProvider,
} from "../invoke";
import { queryKeys } from "./queryKeys";
import type { Provider } from "../invoke";

/** Fetch all providers. */
export function useProviders() {
  return useQuery<Provider[]>({
    queryKey: queryKeys.providers.lists(),
    queryFn: () => listProviders().then((v) => (Array.isArray(v) ? v : [])),
  });
}

/** Mutation to create a new provider. Invalidates provider list on success. */
export function useCreateProvider() {
  const qc = useQueryClient();
  return useMutation({
    mutationFn: (name: string) => createProvider(name),
    onSuccess: () => {
      void qc.invalidateQueries({ queryKey: queryKeys.providers.lists() });
    },
  });
}

/** Mutation to update a provider's name. Invalidates provider list on success. */
export function useUpdateProvider() {
  const qc = useQueryClient();
  return useMutation({
    mutationFn: ({ id, name }: { id: string; name: string }) =>
      updateProvider(id, name),
    onSuccess: () => {
      void qc.invalidateQueries({ queryKey: queryKeys.providers.lists() });
    },
  });
}

/** Mutation to delete a provider. Invalidates provider and model lists on success. */
export function useDeleteProvider() {
  const qc = useQueryClient();
  return useMutation({
    mutationFn: (id: string) => deleteProvider(id),
    onSuccess: () => {
      void qc.invalidateQueries({ queryKey: queryKeys.providers.lists() });
      void qc.invalidateQueries({ queryKey: queryKeys.models.lists() });
    },
  });
}
