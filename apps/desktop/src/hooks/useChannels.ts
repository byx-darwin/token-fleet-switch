import { useQuery, useMutation, useQueryClient } from "@tanstack/react-query";
import {
  listChannels,
  createChannel,
  updateChannel,
  deleteChannel,
  listChannelModels,
  createChannelModel,
  updateChannelModel,
  deleteChannelModel,
  testChannelConnection,
  reorderChannels,
} from "../invoke";
import { queryKeys } from "./queryKeys";
import type { Channel, ChannelModelBinding } from "../invoke";

/** Fetch all channels. */
export function useChannels() {
  return useQuery<Channel[]>({
    queryKey: queryKeys.channels.lists(),
    queryFn: () => listChannels().then((v) => (Array.isArray(v) ? v : [])),
  });
}

/** Mutation to create a channel. Invalidates channel list on success. */
export function useCreateChannel() {
  const qc = useQueryClient();
  return useMutation({
    mutationFn: (args: Parameters<typeof createChannel>[0]) =>
      createChannel(args),
    onSuccess: () =>
      void qc.invalidateQueries({ queryKey: queryKeys.channels.lists() }),
  });
}

/** Mutation to update a channel. Invalidates channel list and detail on success. */
export function useUpdateChannel() {
  const qc = useQueryClient();
  return useMutation({
    mutationFn: (args: Parameters<typeof updateChannel>[0]) =>
      updateChannel(args),
    onSuccess: (_, { id }) => {
      void qc.invalidateQueries({ queryKey: queryKeys.channels.lists() });
      void qc.invalidateQueries({ queryKey: queryKeys.channels.detail(id) });
    },
  });
}

/** Mutation to delete a channel. Invalidates channel list on success. */
export function useDeleteChannel() {
  const qc = useQueryClient();
  return useMutation({
    mutationFn: (id: string) => deleteChannel(id),
    onSuccess: () =>
      void qc.invalidateQueries({ queryKey: queryKeys.channels.lists() }),
  });
}

/** Fetch channel-model bindings for a specific channel. */
export function useChannelBindings(channelId: string) {
  return useQuery<ChannelModelBinding[]>({
    queryKey: queryKeys.channels.bindings(channelId),
    queryFn: () =>
      listChannelModels(channelId).then((v) =>
        Array.isArray(v) ? v : [],
      ),
    enabled: !!channelId,
  });
}

/** Mutation to create a channel-model binding. */
export function useCreateChannelBinding() {
  const qc = useQueryClient();
  return useMutation({
    mutationFn: (args: Parameters<typeof createChannelModel>[0]) =>
      createChannelModel(args),
    onSuccess: (_, { channelId }) =>
      void qc.invalidateQueries({
        queryKey: queryKeys.channels.bindings(channelId),
      }),
  });
}

/** Mutation to update a channel-model binding. */
export function useUpdateChannelBinding() {
  const qc = useQueryClient();
  return useMutation({
    mutationFn: (args: Parameters<typeof updateChannelModel>[0]) =>
      updateChannelModel(args),
    onSuccess: (_, { channelId }) =>
      void qc.invalidateQueries({
        queryKey: queryKeys.channels.bindings(channelId),
      }),
  });
}

/** Mutation to delete a channel-model binding. */
export function useDeleteChannelBinding() {
  const qc = useQueryClient();
  return useMutation({
    mutationFn: (args: { channelId: string; modelId: string }) =>
      deleteChannelModel(args.channelId, args.modelId),
    onSuccess: (_, { channelId }) =>
      void qc.invalidateQueries({
        queryKey: queryKeys.channels.bindings(channelId),
      }),
  });
}

/** Mutation to test a channel's upstream API connectivity. */
export function useTestChannelConnection() {
  return useMutation({
    mutationFn: (channelId: string) => testChannelConnection(channelId),
  });
}

/** Mutation to reorder channels. Invalidates channel list on success. */
export function useReorderChannels() {
  const qc = useQueryClient();
  return useMutation({
    mutationFn: ({
      modelId,
      channelIds,
    }: {
      modelId: string;
      channelIds: string[];
    }) => reorderChannels(modelId, channelIds),
    onSuccess: () =>
      void qc.invalidateQueries({ queryKey: queryKeys.channels.lists() }),
  });
}
