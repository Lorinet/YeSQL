import 'dart:convert';

import 'package:equatable/equatable.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:shared_preferences/shared_preferences.dart';

import '../data/server.dart';
import '../data/servers.dart';

final serverProvider = StateNotifierProvider<ActiveServerState, ServerState>((
  ref,
) {
  return ActiveServerState();
});

final getServers = FutureProvider<List<Server>>((ref) async {
  SharedPreferences prefs = await SharedPreferences.getInstance();
  Servers servers = Servers(servers: []);
  if (!prefs.containsKey("servers")) {
    await ref.read(setServers(servers.servers).future);
  } else {
    servers = Servers.fromJson(jsonDecode(prefs.getString("servers")!));
  }
  return servers.servers;
});

final AutoDisposeFutureProviderFamily<void, List<Server>> setServers =
    AutoDisposeFutureProvider.family<void, List<Server>>((ref, servers) async {
      SharedPreferences prefs = await SharedPreferences.getInstance();
      await prefs.setString(
        "servers",
        jsonEncode(Servers(servers: servers).toJson()),
      );
      ref.invalidate(getServers);
    });

final AutoDisposeFutureProviderFamily<void, Server> addServer =
    AutoDisposeFutureProvider.family<void, Server>((ref, db) async {
      List<Server> servers = await ref.read(getServers.future);
      if (servers.where((serv) => serv.name == db.name).firstOrNull != null) {
        throw Exception("Server ${db.name} already exists!");
      }
      servers.add(db);
      await ref.read(setServers(servers).future);
    });

final AutoDisposeFutureProviderFamily<void, String> deleteServer =
    AutoDisposeFutureProvider.family<void, String>((ref, name) async {
      List<Server> servers = await ref.read(getServers.future);
      if (servers.where((serv) => serv.name == name).firstOrNull == null) {
        throw Exception("Server ${name} does not exist!");
      }
      servers.removeWhere((serv) => serv.name == name);
      await ref.read(setServers(servers).future);
    });

final AutoDisposeFutureProviderFamily<void, String> useServer =
    AutoDisposeFutureProvider.family<void, String>((ref, name) async {
      List<Server> servers = await ref.read(getServers.future);
      Server? db = servers.where((serv) => serv.name == name).firstOrNull;
      if (db == null) {
        throw Exception("Server ${name} does not exist!");
      }
      ref.read(serverProvider.notifier).useServer(db);
    });

class ServerState extends Equatable {
  final Server? server;

  const ServerState({required this.server});

  @override
  List<Object?> get props => [server];
}

class ActiveServerState extends StateNotifier<ServerState> {
  ActiveServerState() : super(ServerState(server: null));

  void useServer(Server server) async {
    state = ServerState(server: server);
  }
}
