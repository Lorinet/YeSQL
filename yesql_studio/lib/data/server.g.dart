// GENERATED CODE - DO NOT MODIFY BY HAND

part of 'server.dart';

// **************************************************************************
// JsonSerializableGenerator
// **************************************************************************

Server _$ServerFromJson(Map<String, dynamic> json) => Server(
  name: json['name'] as String,
  host: json['host'] as String,
  port: (json['port'] as num).toInt(),
  user: json['user'] as String,
  password: json['password'] as String,
);

Map<String, dynamic> _$ServerToJson(Server instance) => <String, dynamic>{
  'name': instance.name,
  'host': instance.host,
  'port': instance.port,
  'user': instance.user,
  'password': instance.password,
};
