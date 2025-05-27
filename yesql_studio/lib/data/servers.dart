import 'package:json_annotation/json_annotation.dart';
import 'package:yesql_studio/data/server.dart';
part 'servers.g.dart';

@JsonSerializable()
class Servers {
  final List<Server> servers;

  const Servers({required this.servers});


  factory Servers.fromJson(Map<String, dynamic> json) => _$ServersFromJson(json);
  Map<String, dynamic> toJson() => _$ServersToJson(this);
}