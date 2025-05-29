import 'dart:convert';

import 'package:equatable/equatable.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:shared_preferences/shared_preferences.dart';

import '../data/server.dart';
import '../data/servers.dart';

final serverProvider = StateNotifierProvider<ServerNotifier, ServerState>((ref) {
  return ServerNotifier();
});

class ServerState extends Equatable {
  final Server? server;
  const ServerState({required this.server});

  @override
  List<Object?> get props => [server];
}

class ServerNotifier extends StateNotifier<ServerState> {
  ServerNotifier() : super(ServerState(server: null));

  Future<List<Server>> getServers() async {
    SharedPreferences prefs = await SharedPreferences.getInstance();
    Servers servers = Servers(servers: []);
    if (!prefs.containsKey("servers")) {
      await setServers(servers.servers);
    } else {
      servers = Servers.fromJson(jsonDecode(prefs.getString("servers")!));
    }
    return servers.servers;
  }

  Future<void> setServers(List<Server> servers) async {
    SharedPreferences prefs = await SharedPreferences.getInstance();
    await prefs.setString(
      "servers",
      jsonEncode(Servers(servers: servers).toJson()),
    );
  }

  Future<void> addServer(Server db) async {
    List<Server> servers = await getServers();
    if (servers.where((serv) => serv.name == db.name).firstOrNull != null) {
      throw Exception("Server ${db.name} already exists!");
    }
    servers.add(db);
    await setServers(servers);
  }

  Future<void> deleteServer(String name) async {
    List<Server> servers = await getServers();
    if (servers.where((serv) => serv.name == name).firstOrNull == null) {
      throw Exception("Server ${name} does not exist!");
    }
    servers.removeWhere((serv) => serv.name == name);
    await setServers(servers);
  }

  Future<void> useServer(String name) async {
    List<Server> servers = await getServers();
    Server? db = servers.where((serv) => serv.name == name).firstOrNull;
    if (db == null) {
      //throw Exception("Server ${name} does not exist!");
      db = Server(name: "test", host: "localhost", port: 1234, user: "", password: "");
    }
    state = ServerState(server: db);
  }
}
