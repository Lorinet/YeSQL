import 'package:equatable/equatable.dart';
import 'package:json_annotation/json_annotation.dart';
part 'server.g.dart';

@JsonSerializable()
class Server extends Equatable {
  final String name;
  final String host;
  final int port;
  final String user;
  final String password;

  const Server({required this.name, required this.host, required this.port, required this.user, required this.password});


  factory Server.fromJson(Map<String, dynamic> json) => _$ServerFromJson(json);
  Map<String, dynamic> toJson() => _$ServerToJson(this);

  @override
  List<Object?> get props => [name, host, port, user, password];
}